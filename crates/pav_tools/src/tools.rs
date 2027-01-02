//! The tool registry. Add a tool: write a `fn(&mut Session, &Args) -> Result<Output>` and list
//! it in `TOOLS`. It is then available from the CLI, the REPL and MCP.

use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result, anyhow, bail};
use pav_core::params::{self, ParamValue};
use serde_json::{Map, Value, json};

use crate::session::Session;

pub type Args = Map<String, Value>;

pub enum Output {
    Json(Value),
    /// A PNG image plus metadata (also saved to `path`).
    Image {
        png: Vec<u8>,
        path: Option<PathBuf>,
        meta: Value,
    },
}

pub struct Arg {
    pub name: &'static str,
    /// JSON schema type: string, number, integer, boolean.
    pub kind: &'static str,
    pub help: &'static str,
}

pub struct Tool {
    pub name: &'static str,
    pub help: &'static str,
    pub args: &'static [Arg],
    pub run: fn(&mut Session, &Args) -> Result<Output>,
}

pub(crate) const fn arg(name: &'static str, kind: &'static str, help: &'static str) -> Arg {
    Arg { name, kind, help }
}

/// The tools by what they are for: `pav help`, the MCP server's `tool` gateway. Every tool is in
/// one family (a test checks).
pub static FAMILIES: &[(&str, &[&str])] = &[
    ("Run a scene", &["scenes", "load", "step", "status", "input", "player", "entities", "npcs", "spawn", "despawn", "teleport"]),
    ("Look", &["capture", "filmstrip", "camera", "camera_bench", "see", "ui", "look", "gpu"]),
    ("Check", &["play", "api", "bench", "feel", "course", "record_save", "replay", "rewind", "snapshot_save", "snapshot_load"]),
    ("Tune", &["params", "set"]),
    ("Levels as data", &["rooms", "room", "goto", "room_check", "room_reload", "room_reset", "stream", "signal", "guide"]),
    ("Sound and words", &["audio_capture", "lines"]),
    ("Assets", &["assets", "asset_edit", "asset_preview", "asset_spawn", "asset_import", "studio_status"]),
    ("Animation", &["clips", "anim_edit", "anim_preview", "anim_reload", "animsheet", "clip_import", "mocap"]),
    ("Creatures", &["creature_catalog", "creature_edit", "creature_preview", "creature_status"]),
    (
        "Shardfall",
        &[
            "game",
            "hero",
            "monster",
            "autoplay",
            "campaign",
            "skills",
            "game_reload",
            "loot_roll",
            "give",
            "inventory",
            "game_cmd",
            "tree",
            "tree_map",
            "genome",
            "bestiary",
            "boss",
            "turntable",
            "level",
            "levelmap",
            "go",
            "goto_feature",
            "theme_swatch",
        ],
    ),
];

pub static TOOLS: &[Tool] = &[
    Tool { name: "scenes", help: "List built-in scenes.", args: &[], run: t_scenes },
    Tool {
        name: "load",
        help: "Start a fresh simulation of a scene.",
        args: &[arg("scene", "string", "scene name (see `scenes`)"), arg("seed", "integer", "world seed (default 1)")],
        run: t_load,
    },
    Tool {
        name: "step",
        help: "Advance the simulation N ticks as fast as possible.",
        args: &[arg("ticks", "integer", "number of ticks (default 1)")],
        run: t_step,
    },
    Tool { name: "status", help: "Tick, time, entity/block counts and state hash.", args: &[], run: t_status },
    Tool {
        name: "lines",
        help: "Game text (AI Hub Languages): set the language, show a line, write the book.",
        args: &[
            arg("lang", "string", "code; tests: en-XA zh-XC ar-XB"),
            arg("id", "string", "a line to show"),
            arg("out", "string", "write the game-lines JSON here"),
        ],
        run: t_lines,
    },
    Tool {
        name: "entities",
        help: "List entities (id, name, position).",
        args: &[arg("name", "string", "only entities whose name contains this")],
        run: t_entities,
    },
    Tool {
        name: "params",
        help: "List tunable parameters (sim.*, camera.*, view.*) with values and ranges.",
        args: &[arg("prefix", "string", "only paths starting with this")],
        run: t_params,
    },
    Tool {
        name: "set",
        help: "Set a parameter: path=value.",
        args: &[arg("path", "string", "parameter path, e.g. camera.tilt"), arg("value", "string", "new value")],
        run: t_set,
    },
    Tool {
        name: "camera",
        help: "What captures look from: a preset (no args lists them) or a point of your own (eye= at=), until preset=default, the player's own view.",
        args: &[
            arg("preset", "string", "preset name"),
            arg("eye", "array", "[x, y, z] where from"),
            arg("at", "array", "[x, y, z] looked at (default: the player)"),
            arg("fov", "number", "degrees (default 60)"),
        ],
        run: t_camera,
    },
    Tool {
        name: "capture",
        help: "Render a screenshot (PNG) with the software/real GPU.",
        args: &[
            arg("out", "string", "output path (default out/capture-<tick>.png)"),
            arg("width", "integer", "default 960"),
            arg("height", "integer", "default 540"),
            arg("stats", "string", "true adds render cost; only returns it without an image"),
            arg("ui", "boolean", "the game UI over it (default: in a game)"),
        ],
        run: t_capture,
    },
    Tool {
        name: "bench",
        help: "Measure ticks per second; frames= a drawn frame's cost too; profile=true where the time goes.",
        args: &[
            arg("ticks", "integer", "ticks to run (default 600)"),
            arg("frames", "integer", "draw this many, a tick before each"),
            arg("profile", "boolean", "phases: [ms, calls] per tick"),
            arg("bot", "boolean", "the game's bot plays"),
            arg("width", "integer", ""),
            arg("height", "integer", ""),
        ],
        run: t_bench,
    },
    Tool { name: "gpu", help: "Describe the GPU adapter used for captures.", args: &[], run: t_gpu },
    Tool {
        name: "player",
        help: "Player state: feet position, velocity, grounded, posture, climbing.",
        args: &[],
        run: t_player,
    },
    Tool {
        name: "input",
        help: "Drive the player: hold a move direction/buttons for N ticks (press, look and menu: the first tick only).",
        args: &[
            arg("move", "array", "[x, z] world direction, e.g. [1, 0] = east, [0, -1] = north"),
            arg("hold", "string", "held buttons, comma separated: jump,crouch,crawl,use,focus,interact,sprint,primary"),
            arg("press", "string", "buttons pressed on the first tick"),
            arg("aim", "array", "[x, y, z] aim point (bomb throws)"),
            arg("look", "array", "[x, y] turn a game's view (radians)"),
            arg("sticks", "array", "[lx, ly, rx, ry] as pushed (games)"),
            arg("triggers", "array", "[l2, r2] 0..1 (games)"),
            arg("menu", "boolean", "Esc / Options, for a game's own pause"),
            arg("seat", "integer", "another player's seat (1..) instead of the first's"),
            arg("ticks", "integer", "ticks to run (default 1)"),
        ],
        run: t_input,
    },
    Tool {
        name: "spawn",
        help: "Spawn a prop.",
        args: &[
            arg("shape", "string", "box | sphere | capsule | cylinder | rounded_box"),
            arg("size", "array", "box: [hx,hy,hz] half extents; sphere: [r]; capsule/cylinder: [half_height, r]"),
            arg("pos", "array", "[x, y, z]"),
            arg("color", "string", "#rrggbb"),
            arg("body", "string", "dynamic (default) | fixed | kinematic | none"),
            arg("name", "string", "entity name"),
        ],
        run: t_spawn,
    },
    Tool { name: "despawn", help: "Remove an entity.", args: &[arg("id", "integer", "entity id")], run: t_despawn },
    Tool {
        name: "teleport",
        help: "Move an entity (default: the player; for characters pos = feet).",
        args: &[arg("id", "integer", "entity id (default player)"), arg("pos", "array", "[x, y, z]")],
        run: t_teleport,
    },
    Tool {
        name: "rewind",
        help: "Go back in time: ticks=N back, or to tick=T. Starts a new timeline.",
        args: &[arg("ticks", "integer", "ticks back"), arg("tick", "integer", "absolute tick")],
        run: t_rewind,
    },
    Tool {
        name: "snapshot_save",
        help: "Save the full state to a file.",
        args: &[arg("path", "string", "file path")],
        run: t_snap_save,
    },
    Tool { name: "snapshot_load", help: "Load a state file.", args: &[arg("path", "string", "file path")], run: t_snap_load },
    Tool {
        name: "record_save",
        help: "Save the inputs since the scene started as a replay file (JSON).",
        args: &[arg("path", "string", "file path")],
        run: t_record_save,
    },
    Tool { name: "rooms", help: "List rooms in the world (key, name, wing, bounds, entrance).", args: &[], run: t_rooms },
    Tool {
        name: "room",
        help: "Info card of a room (default: the one the player is in).",
        args: &[arg("key", "string", "room key")],
        run: t_room,
    },
    Tool {
        name: "guide",
        help: "The field guide: words the station guides use (term=, search=), or every room's ask-for-it phrases (asks=true).",
        args: &[
            arg("term", "string", "a word, e.g. bloom"),
            arg("search", "string", "find words mentioning this"),
            arg("asks", "boolean", "every room's ask-for-it phrases"),
        ],
        run: t_guide,
    },
    Tool {
        name: "goto",
        help: "Teleport the player into a room (room=key), to the plaza (room=hub) or to a position.",
        args: &[arg("room", "string", "room key or 'hub'"), arg("pos", "array", "[x, y, z] feet position")],
        run: t_goto,
    },
    Tool {
        name: "room_reset",
        help: "Rebuild a room from its definition (default: current room).",
        args: &[arg("key", "string", "room key")],
        run: t_room_reset,
    },
    Tool {
        name: "room_check",
        help: "Validate a room file without loading it. Returns errors with line/column.",
        args: &[arg("path", "string", "path to a .toml room file")],
        run: t_room_check,
    },
    Tool {
        name: "room_reload",
        help: "Re-read room files from the rooms directory and rebuild changed rooms (hot reload).",
        args: &[],
        run: t_room_reload,
    },
    Tool {
        name: "stream",
        help: "Streaming state: active/dormant regions. point=[x,y,z] adds an interest point, clear=true removes them.",
        args: &[arg("point", "array", "[x, y, z] extra interest point"), arg("clear", "boolean", "remove extra points")],
        run: t_stream,
    },
    Tool {
        name: "filmstrip",
        help: "Capture N frames, `every` ticks apart (optionally driving the player), tiled into one PNG.",
        args: &[
            arg("frames", "integer", "number of frames (default 8)"),
            arg("every", "integer", "ticks between frames (default 10)"),
            arg("columns", "integer", "tiles per row (default 4)"),
            arg("width", "integer", "frame width (default 320)"),
            arg("height", "integer", "frame height (default 180)"),
            arg("move", "array", "[x, z] move direction while recording"),
            arg("hold", "string", "held buttons while recording"),
            arg("press", "string", "buttons pressed at the start"),
            arg("out", "string", "output path"),
        ],
        run: t_filmstrip,
    },
    Tool {
        name: "camera_bench",
        help: "Render the current moment from several camera setups, tiled into one PNG.",
        args: &[
            arg("presets", "string", "comma-separated preset names or tilt angles (default: all presets)"),
            arg("columns", "integer", "tiles per row (default 4)"),
            arg("width", "integer", "tile width (default 320)"),
            arg("height", "integer", "tile height (default 180)"),
            arg("out", "string", "output path"),
        ],
        run: t_camera_bench,
    },
    Tool {
        name: "npcs",
        help: "Non-player characters and creatures: body plan, feet, velocity, brain, steps taken, flinch.",
        args: &[arg("name", "string", "only names starting with this")],
        run: t_npcs,
    },
    Tool {
        name: "signal",
        help: "Send a pad signal (spawners listening for it fire on the next tick), then step 1 tick.",
        args: &[arg("name", "string", "signal name, e.g. drop or clear")],
        run: t_signal,
    },
    Tool {
        name: "course",
        help: "Course state: current run (timer, gates, hits, falls), last result, best times, checkpoint.",
        args: &[],
        run: t_course,
    },
    Tool {
        name: "feel",
        help: "Feel metrics of the player: response ticks, time to top speed, stopping, turnaround, last jump.",
        args: &[],
        run: t_feel,
    },
    Tool {
        name: "audio_capture",
        help: "Hear it: run N ticks, or one sound= or piece of music=, to a .wav, its loudness and tone in numbers, and a spectrogram (picture=).",
        args: &[
            arg("sound", "string", "a sound of sound/sounds.toml (list: all names)"),
            arg("say", "string", "with sound=voice.man (or another voice): a line it says"),
            arg("music", "string", "a track of sound/music.toml"),
            arg("intensity", "number", "0 calm .. 1 a fight (music's parts)"),
            arg("seconds", "number", "how long, for sound= and music="),
            arg("picture", "string", "output .png: pitch up, time across"),
            arg("ticks", "integer", "ticks to run (default 180)"),
            arg("move", "array", "[x, z] move direction"),
            arg("hold", "string", "held buttons"),
            arg("press", "string", "buttons pressed on the first tick"),
            arg("aim", "array", "[x, y, z] aim point"),
            arg("out", "string", "output .wav path"),
        ],
        run: t_audio_capture,
    },
    Tool {
        name: "replay",
        help: "Rebuild the scene from a replay file, run all its inputs and verify the final state hash.",
        args: &[arg("path", "string", "file path")],
        run: t_replay,
    },
    // ---- Shardfall (game_tools.rs)
    Tool {
        name: "game",
        help: "Shardfall status: the hero (level, life, gold, skills), monsters by family and rarity, the wave.",
        args: &[],
        run: crate::game_tools::t_game,
    },
    Tool {
        name: "hero",
        help: "Change the hero: another character (character=KEY: game/heroes.toml; each has their own hero, a shared stash), level, gold, xp to add, a bar skill (slot=0..5 skill=key), full heal.",
        args: &[
            arg("character", "string", "play as this character (wanderer, kestrel, ysolde...)"),
            arg("level", "integer", "set the level"),
            arg("hardness", "string", "how strong foes are: story | normal | hard | brutal | nightmare"),
            arg("gold", "integer", "set gold"),
            arg("xp", "number", "experience to add"),
            arg("slot", "integer", "bar slot 0-5 (with skill)"),
            arg("skill", "string", "skill key for the slot"),
            arg("heal", "boolean", "refill life, mana and potions"),
        ],
        run: crate::game_tools::t_hero,
    },
    Tool {
        name: "monster",
        help: "Spawn monsters of a family near the hero (or at pos). Lists families with no arguments.",
        args: &[
            arg("family", "string", "family key (game/monsters.toml)"),
            arg("level", "integer", "monster level (default: the hero's)"),
            arg("rarity", "string", "normal | magic | rare | unique"),
            arg("count", "integer", "how many (default 1)"),
            arg("pos", "array", "[x, y, z] feet position (default: 6 m in front of the hero)"),
            arg("aggro", "boolean", "start hunting the hero (default true)"),
        ],
        run: crate::game_tools::t_monster,
    },
    Tool {
        name: "play",
        help: "A games/ game's HUD, outcome and status.",
        args: &[
            arg("bot", "boolean", "its bot plays until won or lost"),
            arg("ticks", "integer", "the bot's cap (3600); without bot, so many with nothing pressed"),
            arg("seeds", "integer", "bot runs on seeds 1..N"),
            arg(
                "vary",
                "string",
                "with seeds: other numbers of the level's [game] table, no file changed: bow.cost=40,50,60; lives=3,5",
            ),
            arg("choose", "integer", "take this row of its menu"),
            arg("take", "string", "take its buttons or spots, by id or label, in turn: 12,Build"),
            arg("seat", "integer", "who takes: another player's seat (1..)"),
            arg("players", "integer", "so many in one world, each by the bot"),
            arg("versus", "boolean", "they play against each other"),
            arg("set", "string", "go to this place of it, or place/marker"),
            arg("map", "boolean", "the walkable floor as text, a letter a metre, with who stands where"),
            arg("side", "boolean", "the same from the side: what is solid where the player is, and how high"),
            arg("log", "boolean", "with bot or ticks: what happened when: status, sounds, words"),
            arg("trace", "integer", "with bot or ticks: where the player (seat=) was every N ticks"),
        ],
        run: crate::play_tools::t_play,
    },
    Tool {
        name: "api",
        help: "What a game can call: signatures with their documentation, from the source as it is. No args: the modules.",
        args: &[
            arg("find", "string", "words: path walk, spawn prop, colour"),
            arg("name", "string", "one item whole: SimEvent, Sim::pop"),
            arg("limit", "integer", "rows (12)"),
        ],
        run: crate::api_tools::t_api,
    },
    Tool {
        name: "autoplay",
        help: "Let a bot play for N seconds (fight, skills, potions, dodge telegraphs); reports kills, deaths, damage taken and by whom, xp, gold.",
        args: &[
            arg("seconds", "number", "how long (default 30)"),
            arg("goal", "array", "[x, y, z] to walk to when no monsters are near"),
        ],
        run: crate::game_tools::t_autoplay,
    },
    Tool {
        name: "skills",
        help: "Every skill (hero and monster) with its numbers, from game/skills.toml.",
        args: &[arg("key", "string", "only this skill")],
        run: crate::game_tools::t_skills,
    },
    Tool {
        name: "game_reload",
        help: "Re-read the game data folder (./game or $PAV_GAME) for live editing; reports errors.",
        args: &[],
        run: crate::game_tools::t_game_reload,
    },
    Tool {
        name: "loot_roll",
        help: "Roll items without playing (item level, rarity, slot, count): full tooltips, or a summary of many rolls (rarity spread, affix frequency, value ranges) to check loot tables.",
        args: &[
            arg("level", "integer", "item level (default the hero's or 10)"),
            arg("rarity", "string", "normal | magic | rare | unique (default: rolled)"),
            arg("slot", "string", "weapon | offhand | helmet | body | gloves | boots | belt | amulet | ring"),
            arg("count", "integer", "how many (default 5; more than 20 gives a summary)"),
            arg("bonus", "number", "item rarity bonus in percent"),
            arg("seed", "integer", "random seed (default 1)"),
        ],
        run: crate::game_tools::t_loot_roll,
    },
    Tool {
        name: "give",
        help: "Give the hero an item: a unique by key, or a rolled item (level, rarity, slot); optionally wear it at once.",
        args: &[
            arg("unique", "string", "unique key (game/uniques.toml)"),
            arg("base", "string", "item base key (game/items.toml) for a plain item"),
            arg("level", "integer", "item level (default the hero's)"),
            arg("rarity", "string", "normal | magic | rare | unique"),
            arg("slot", "string", "item slot"),
            arg("equip", "boolean", "wear it now"),
        ],
        run: crate::game_tools::t_give,
    },
    Tool {
        name: "inventory",
        help: "The hero's worn gear, bag and stash with every item described, gold, and the vendor's wares in town.",
        args: &[arg("brief", "boolean", "names only")],
        run: crate::game_tools::t_inventory,
    },
    Tool {
        name: "game_cmd",
        help: "A menu action as the player does it (replays include it): buy, sell, temper, gamble, brew, equip, learn, travel, hardness ... do=help lists them all and what each goes by.",
        args: &[
            arg("do", "string", "the action, or help"),
            arg("id", "integer", "item or tree node id"),
            arg("slot", "string", "equip slot (weapon, offhand, helmet, ring1...) or bar slot 0-5"),
            arg("option", "integer", "a mastery's option, from 0"),
            arg("skill", "string", "skill key for bar"),
            arg("place", "string", "town | arena | lab | level for travel"),
            arg("depth", "integer", "depth for place=level"),
            arg("spot", "integer", "spot for use (the way down, a chest)"),
            arg("rarity", "integer", "sell_all up to / auto_loot from this rarity (0 normal .. 3 unique, 4 off)"),
            arg("name", "string", "a character (game/heroes.toml), a brew, a difficulty"),
        ],
        run: crate::game_tools::t_game_cmd,
    },
    Tool {
        name: "ui",
        help: "The game UI as the player sees it: HUD, windows and touch controls as text; image=true draws it over the game.",
        args: &[
            arg("open", "string", "inventory, character, skills, tree, map, language, title"),
            arg("close", "string", "windows, or all"),
            arg("device", "string", "mouse | pad | touch: kept until you change it"),
            arg("hover", "array", "pointer at [x, y] (tooltips)"),
            arg("click", "array", "press (touch: tap) at [x, y]; what it does is done"),
            arg("tree_zoom", "number", "tree zoom × its opening view (0: all out)"),
            arg("size", "number", "the player's menu size: 0.85, 1 or 1.2"),
            arg("width", "integer", "default 1280"),
            arg("height", "integer", "default 720"),
            arg("image", "boolean", "draw it over a capture"),
            arg("out", "string", "PNG path"),
        ],
        run: crate::game_tools::t_ui,
    },
    Tool {
        name: "tree_map",
        help: "Draw the passive tree (and the first Astral rings) to a PNG: sectors coloured, notables, keystones and masteries ringed, the hero's allocation highlighted.",
        args: &[
            arg("size", "integer", "image size in pixels (default 1200)"),
            arg("rings", "integer", "Astral rings to include (default 2)"),
            arg("out", "string", "PNG path (default out/tree.png)"),
        ],
        run: crate::game_tools::t_tree_map,
    },
    Tool {
        name: "tree",
        help: "The hero's passive tree: points, what the allocation gives; find nodes (find=fire or find=keystone), take=NAME allocates the shortest path to a node, refund=, respec=true, mastery=NAME option=N.",
        args: &[
            arg("find", "string", "search node names and effects ('keystone' lists keystones)"),
            arg("take", "string", "node name or id: allocate the path to it"),
            arg("refund", "string", "node name or id to refund (gold)"),
            arg("respec", "boolean", "reset the whole tree (gold)"),
            arg("learn", "boolean", "spend every point on what suits the hero"),
            arg("mastery", "string", "allocated mastery node name or id"),
            arg("option", "integer", "mastery option index"),
            arg("astral", "boolean", "include the endless rings in find"),
        ],
        run: crate::game_tools::t_tree,
    },
    Tool {
        name: "genome",
        help: "Grow a creature from a seed (Spore-style genome: body, parts, palette, archetype, skills, name); body=/archetype=/element= fix those; spawn=true puts it in the game.",
        args: &[
            arg("seed", "integer", "genome seed"),
            arg("level", "integer", "monster level (default 10)"),
            arg("body", "string", "biped | spider | lizard | beetle | blob"),
            arg("archetype", "string", "brute stalker spitter charger caster swarm bomber summoner tank"),
            arg("element", "string", "physical | fire | cold | lightning | poison"),
            arg(
                "parts",
                "string",
                "parts instead of rolled ones: horns antlers spikes crest tusks mandibles plates eyes orbs wings",
            ),
            arg("spawn", "boolean", "spawn it near the hero"),
        ],
        run: crate::game_tools::t_genome,
    },
    Tool {
        name: "bestiary",
        help: "Generate many genomes and summarise the spread (bodies, archetypes, elements, parts, distinct names) with examples: checks the generator's variety.",
        args: &[
            arg("count", "integer", "how many (default 20)"),
            arg("seed", "integer", "first seed"),
            arg("level", "integer", "level"),
            arg("body", "string", "fix the body"),
            arg("archetype", "string", "fix the archetype"),
            arg("element", "string", "fix the element"),
            arg("parts", "string", "fix the parts, comma separated"),
        ],
        run: crate::game_tools::t_bestiary,
    },
    Tool {
        name: "boss",
        help: "List the designed bosses, or spawn one (key=hollow_king) or a generated one (seed=N) near the hero.",
        args: &[
            arg("key", "string", "boss key"),
            arg("seed", "integer", "generated boss seed"),
            arg("level", "integer", "level"),
        ],
        run: crate::game_tools::t_boss,
    },
    Tool {
        name: "turntable",
        help: "Render a creature alone from several angles into one PNG: seed= (genome, with body/archetype/element), family=, boss=, character=, or the hero; def= lays JSON puppet fields over it. Reports its anatomy.",
        args: &[
            arg("character", "string", "a playable character (game/heroes.toml)"),
            arg("seed", "integer", "genome seed"),
            arg("family", "string", "designed family"),
            arg("boss", "string", "boss key or gen:N"),
            arg("body", "string", "genome body"),
            arg("archetype", "string", "genome archetype"),
            arg("element", "string", "genome element"),
            arg("parts", "string", "genome parts, comma separated (horns,wings,...)"),
            arg("def", "object", "puppet fields over it: colours, proportions, parts, body plan"),
            arg("level", "integer", "its level (default 20)"),
            arg("angles", "integer", "views (default 8)"),
            arg("columns", "integer", "views per row"),
            arg("size", "integer", "pixels per view (default 256)"),
            arg("out", "string", "PNG path"),
        ],
        run: crate::game_tools::t_turntable,
    },
    Tool {
        name: "animsheet",
        help: "Render a creature (default: the hero) acting, frame by frame, into one PNG: skill= (swing= a later combo swing), move= or clip=; def={\"figure\":NAME} draws an imported body.",
        args: &[
            arg("character", "string", "a playable character (game/heroes.toml)"),
            arg("seed", "integer", "genome seed"),
            arg("family", "string", "designed family"),
            arg("boss", "string", "boss key"),
            arg("body", "string", "genome body"),
            arg("archetype", "string", "genome archetype"),
            arg("element", "string", "genome element"),
            arg("parts", "string", "genome parts, comma separated"),
            arg("level", "integer", "its level (default 20)"),
            arg("skill", "string", "skill to perform"),
            arg("swing", "integer", "skill=: which swing of its combo (1, 2, 3...)"),
            arg("move", "string", "a move by name (anim/moves.toml)"),
            arg("hit", "number", "where the hit lands, 0..1 (move=)"),
            arg("side", "number", "-1 plays the move's alternate swing"),
            arg("clip", "string", "a motion clip (SET/Clip or Clip): played start to end"),
            arg("mirror", "boolean", "clip= mirrored left to right"),
            arg("upper", "boolean", "clip= on the upper body only"),
            arg("travel", "boolean", "clip= moving the body as it travels"),
            arg("def", "object", "puppet fields over the subject (JSON)"),
            arg("frames", "integer", "frames (default 8)"),
            arg("columns", "integer", "frames per row"),
            arg("tilt", "number", "camera tilt, degrees (22; the game: 56)"),
            arg("size", "integer", "pixels per frame"),
            arg("out", "string", "PNG path"),
        ],
        run: crate::game_tools::t_animsheet,
    },
    Tool {
        name: "clips",
        help: "The motion clip library (anim/*.json: animation translated from open libraries, as readable key poses): no args lists the sets; find=WORDS searches names, tags and descriptions; name=SET/Clip shows one clip with its source and license; set=NAME lists a set; load=FOLDER adds an on-disk library (cmu, 100style, local: translations that may not be shared). Play one with animsheet clip=.",
        args: &[
            arg("find", "string", "words to search for"),
            arg("name", "string", "SET/Clip (or Clip) to show"),
            arg("set", "string", "a set to list"),
            arg("load", "string", "an on-disk folder of sets under anim/ to add (cmu, 100style, local)"),
            arg("limit", "integer", "results (default 40)"),
        ],
        run: crate::anim_tools::t_clips,
    },
    Tool {
        name: "clip_import",
        help: "Translate an animation library into a clip set (anim/<set>.json). from= .glb (Rigify/Unreal/Mixamo; sources= ids), .fbx, .bvh (at=, loop=, way=), set files or a folder. catalog= (anim/catalogs) adds tags and credits; with \"$pick\" and no from= it cuts CMU, 100STYLE, Bandai Namco or LaFAN1 moments (the last two to anim/local).",
        args: &[
            arg("from", "string", "files (comma separated) or a folder of sets"),
            arg("catalog", "string", "catalog JSON (tags, sources, skips, picks)"),
            arg("set", "string", "the set's name (MESH2MOTION, CMU ...)"),
            arg("sources", "string", "each library's source id, comma separated"),
            arg("rest", "string", "each library's rest-pose clip, comma separated"),
            arg("rm", "string", "each .glb's root-motion twin, comma separated (adds <clip>_RM)"),
            arg("title", "string", "set title"),
            arg("credit", "string", "credit line (default: the catalog's)"),
            arg("clips", "string", "only these clips, comma separated"),
            arg("tol", "number", "key-pose budget in mm (default 30)"),
            arg("fps", "number", "sampling rate (default 30)"),
            arg("blade", "string", "clip names holding these keep a blade direction (default Sword)"),
            arg("at", "string", "a .bvh take's stretch, FROM-TO seconds"),
            arg("loop", "boolean", "a .bvh take loops: cut at its best cycle"),
            arg("min_cycle", "number", "a loop's shortest cycle in seconds (default 0.5)"),
            arg("way", "string", "a .bvh loop's way from the hips: forward, back, left, right"),
            arg("log", "integer", "notes to show (default 60)"),
            arg("name", "string", "the clip's name (one .bvh take)"),
            arg("units", "number", "metres per .bvh unit (default: found from the legs)"),
            arg("list", "boolean", "show the file's rig and clips; write nothing"),
            arg("out", "string", "output file (or folder for a folder)"),
            arg("ledger", "string", "a takes ledger (.tsv) to copy beside a folder"),
        ],
        run: crate::anim_tools::t_clip_import,
    },
    Tool {
        name: "asset_import",
        help: "Model libraries (glTF, OBJ) to format-2 props; rigs to figures. No args: libraries. get=lib/pack downloads; from=FILE|DIR|lib/pack translates (list=true: summary); survey= a ledger; check=FILE measures.",
        args: &[
            arg("get", "string", "lib/pack to download"),
            arg("survey", "string", "lib/pack or folder"),
            arg("from", "string", "model, folder or lib/pack"),
            arg("list", "boolean", "summarise from="),
            arg("fit", "string", "auto, prims, mesh or false"),
            arg("check", "string", "asset file"),
            arg("compare", "boolean", "source/translation image"),
            arg("up", "string", "up axis: y or z"),
            arg("yaw", "number", "degrees, multiple of 90"),
            arg("scale", "number", "metres per file unit"),
            arg("place", "string", "keep, floor or center"),
            arg("out", "string", "output folder or ledger"),
            arg("limit", "integer", "rows shown"),
        ],
        run: crate::asset_import::t_asset_import,
    },
    Tool {
        name: "mocap",
        help: "Open motion-capture databases; no args lists them. find=WORDS searches takes; get=IDS downloads (cmu: all); cut=TAKE fits a moment into a set. survey= measures or translates CMU takes.",
        args: &[
            arg("find", "string", "words to search takes for"),
            arg("lib", "string", "cmu, 100style or all (find)"),
            arg("get", "string", "takes to download, comma separated (cmu: every CMU take)"),
            arg("survey", "string", "ledger (measure the CMU takes) or library (translate them)"),
            arg("subjects", "string", "CMU subjects to survey, comma separated (default all)"),
            arg("cut", "string", "a take to cut a moment from (13_17, Zombie_FW)"),
            arg("at", "string", "FROM-TO seconds (default: where the take moves)"),
            arg("loop", "boolean", "cut at the best cycle and play in place"),
            arg("min_cycle", "number", "a loop's shortest cycle in seconds (a limp: 0.9)"),
            arg("way", "string", "the loop's way from the hips: forward, back, left or right"),
            arg("name", "string", "the clip's name"),
            arg("set", "string", "the set it goes in (default MOCAP)"),
            arg("tags", "string", "tags, space separated"),
            arg("desc", "string", "what the body does"),
            arg("tol", "number", "key-pose budget in mm (default 30; survey=library 50)"),
            arg("fps", "number", "frames a second it is read at (default 30)"),
            arg("title", "string", "a new set's title"),
            arg("limit", "integer", "results (default 30)"),
            arg("out", "string", "set file (default anim/<set>.json)"),
        ],
        run: crate::anim_tools::t_mocap,
    },
    Tool {
        name: "anim_reload",
        help: "Re-read anim/ from disk: the moves table (moves.toml) and the clip sets. Invalid files keep the old data and report the error.",
        args: &[],
        run: crate::anim_tools::t_anim_reload,
    },
    Tool {
        name: "anim_edit",
        help: "Create, copy, inspect, and edit readable animation clips. Edits are validated, saved to WORKSHOP (WORKSHOP_LOCAL for local sources) and shown live; credits are kept. Inspect first, then pass its if_revision. Undo/redo keep 32 changes.",
        args: &[
            arg("action", "string", "create | copy | inspect | key | delete_key | replace | retime | mirror | undo | redo"),
            arg("name", "string", "clip name, or WORKSHOP/Name (inspect also accepts any SET/Clip)"),
            arg("from", "string", "source SET/Clip for copy"),
            arg("duration", "number", "new clip duration in seconds (create)"),
            arg("loop", "boolean", "repeat the new clip (create)"),
            arg("time", "number", "key time in seconds (key or delete_key)"),
            arg("pose", "object", "key channels to change, e.g. {\"armR\":[80,20,50,25,0]} (key)"),
            arg("clip", "object", "complete clip data (replace); source credits are preserved"),
            arg("factor", "number", "duration multiplier (retime); below 1 is faster"),
            arg("if_revision", "string", "expected clip revision from inspect or the last edit"),
            arg("preview", "boolean", "show it in the live preview (default true)"),
            arg("detail", "string", "brief (length, key times, channels) | clip | text | full"),
        ],
        run: crate::animation_tools::t_anim_edit,
    },
    Tool {
        name: "anim_preview",
        help: "View an animation in an isolated studio; the game resumes when it closes. clip=SET/Clip or move=NAME. Same-name edits keep the clock and camera. No args: preview state; action=pose: the sampled pose. capture/filmstrip show the studio.",
        args: &[
            arg("clip", "string", "SET/Clip to view"),
            arg("move", "string", "procedural move to view"),
            arg("playing", "boolean", "true to play, false to pause"),
            arg("time", "number", "seek to this time in seconds"),
            arg("step", "integer", "source frames to step (negative: back)"),
            arg("speed", "number", "playback speed multiplier"),
            arg("repeat", "boolean", "repeat the preview"),
            arg("mirror", "boolean", "swap left and right"),
            arg("upper", "boolean", "the upper body only"),
            arg("travel", "boolean", "show the clip's root motion"),
            arg("side", "number", "procedural move side (-1 or 1)"),
            arg("hit", "number", "procedural move hit point, 0..1"),
            arg("action", "string", "status | open | play | pause | restart | pose (joints) | close | fit (frame the motion)"),
            arg("close", "boolean", "close the studio and resume the game"),
        ],
        run: crate::preview_tools::t_anim_preview,
    },
    Tool {
        name: "assets",
        help: "Find assets by words or likeness; kind=clip|creature|material; shelf=prop|clip.",
        args: &[
            arg("kind", "string", "default prop"),
            arg("find", "string", "words; synonyms match"),
            arg("category", "string", "e.g. furniture, lighting"),
            arg("tags", "string", "required tags; @sit: a socket"),
            arg("tier", "string", "standard, checked, disk, local, workshop"),
            arg("similar", "string", "rank like this asset"),
            arg("limit", "integer", "rows per page (20, ≤100)"),
            arg("page", "integer", "page (1)"),
            arg("reindex", "string", "templates, pack, store, hall"),
            arg("shelf", "string", "prop or clip"),
        ],
        run: crate::asset_search::t_assets,
    },
    Tool {
        name: "asset_edit",
        help: "Create, copy, inspect or edit objects made of named primitive parts. patch: one atomic ops batch, one undo step; pass if_revision. action=schema is the field guide.",
        args: &[
            arg("kind", "string", "default prop"),
            arg("action", "string", "default inspect; surface, rebuild: kind=creature only"),
            arg("name", "string", "lowercase name or WORKSHOP/name; inspect also reads BUILTIN/name"),
            arg("from", "string", "copy source, e.g. BUILTIN/bench, LIB/core/x"),
            arg("template", "string", "box, crate, bench or lantern (default box)"),
            arg("description", "string", "description for create or copy"),
            arg("asset", "object", "a whole definition (create, replace)"),
            arg("ops", "array", "the patch batch, applied atomically"),
            arg("if_revision", "string", "the last reply's revision; a stale one is refused"),
            arg("preview", "boolean", "show it on the stage (default true)"),
            arg("legend", "boolean", "inspect: the axes legend"),
            arg("bounds", "boolean", "inspect: bounds in metres"),
            arg("resolved", "boolean", "inspect: every drawn part after copies"),
            arg("topic", "string", "schema: one section, e.g. ops"),
            arg("format", "integer", "schema: 1 for format 1"),
            arg("dry_run", "boolean", "reply without saving"),
            arg("target", "string", "check: target size WxHxD in cm"),
            arg("all", "boolean", "check: every finding"),
            arg("review", "string", "publish to LIB/core: the sheet review"),
        ],
        run: crate::asset_tools::t_asset_edit,
    },
    Tool {
        name: "asset_preview",
        help: "Show an object on the isolated stage (the world pauses): name selects, fit frames, turntable spins, close returns. views= returns one PNG of several sides.",
        args: &[
            arg("kind", "string", "default prop"),
            arg("action", "string", "default status; pose: kind=creature only"),
            arg("name", "string", "BUILTIN/name or WORKSHOP/name"),
            arg("close", "boolean", "return to the preserved world"),
            arg("playing", "boolean", "run or pause the turntable clock"),
            arg("time", "number", "turntable time in seconds"),
            arg("step", "integer", "1/60 s frames to step (negative: back)"),
            arg("speed", "number", "turntable speed multiplier"),
            arg("turntable", "boolean", "spin while the clock runs"),
            arg("yaw", "number", "base rotation in degrees"),
            arg("scale", "number", "uniform preview scale"),
            arg("seed", "integer", "variant: chance, jitter, pick"),
            arg("params", "object", "family knobs {\"height\":70}; or name=NAME:preset"),
            arg("views", "array", "true (front,right,back,iso), or sides and degrees"),
            arg("elevation", "number", "views: degrees above the horizon (20), or game"),
            arg("tile", "integer", "views: pixels per side (default 240)"),
            arg("figure", "boolean", "views: add a 1.8 m figure for scale"),
            arg("compare", "string", "kind=material: a,b more rows"),
            arg("view", "string", "kind=material: close or game"),
        ],
        run: crate::asset_preview_tools::t_asset_preview,
    },
    Tool {
        name: "creature_catalog",
        help: "Discover the pinned local SpawnForge generator: templates, body modules, wings, tails, parts, animation and surface parameters (local; never launches Node). Use its named paths in creature_edit patch ops.",
        args: &[
            arg("kind", "string", "filter generator modules by kind"),
            arg("module", "string", "inspect one generator module by id"),
            arg("find", "string", "search module names and parameter documentation"),
            arg("schema", "boolean", "return the complete SpawnForge blueprint JSON schema"),
        ],
        run: crate::creature_tools::t_creature_catalog,
    },
    Tool {
        name: "creature_edit",
        help: "Create and revise procedural rigged creatures: create (bundled template, blueprint or seeded theme), patch (atomic named-path SpawnForge ops), surface (skin), copy, inspect, replace, undo, redo, rebuild. Pass if_revision from inspect or the last job. Builds are asynchronous: poll creature_status until published or failed before a capture; a failed job keeps the last good stage. The CLI waits.",
        args: &[
            arg("action", "string", "create | copy | inspect | patch | surface | replace | undo | redo | rebuild"),
            arg("name", "string", "lowercase leaf or CREATURE/name"),
            arg("template", "string", "create from a bundled template id; default ridgeback_stalker"),
            arg("theme", "string", "create from a catalog theme (seed, constraints)"),
            arg("seed", "integer", "deterministic theme seed; default 1"),
            arg("constraints", "object", "theme-generation constraints from the catalog"),
            arg("blueprint", "object", "complete SpawnForge blueprint for create or replace"),
            arg("from", "string", "existing creature source for copy"),
            arg("quality", "string", "low | medium | high (new: medium; else kept)"),
            arg("ops", "array", "named-path set/add/remove/mirror/scale operations; one build and one undo step"),
            arg("skin", "object", "complete SpawnForge skin settings for action=surface"),
            arg("if_revision", "string", "expected source revision; absent for a new creature"),
            arg("preview", "boolean", "show it once built, unless the user moved on (default true)"),
        ],
        run: crate::creature_tools::t_creature_edit,
    },
    Tool {
        name: "creature_preview",
        help: "View compiled creatures with the game's renderer. action=open resumes or opens a stage; select name, play/pause, scrub, step, turntable, fit; action=pose returns joints. Uncompiled sources need creature_edit action=rebuild.",
        args: &[
            arg("action", "string", "status | open | fit | close | play | pause | restart | pose"),
            arg("name", "string", "CREATURE/name or lowercase leaf"),
            arg("clip", "string", "named baked clip, or rest for the rest pose"),
            arg("time", "number", "clip seconds; scrubbing pauses unless playing=true"),
            arg("playing", "boolean", "run or pause playback"),
            arg("speed", "number", "playback speed in 0.05..8"),
            arg("looping", "boolean", "repeat the selected clip"),
            arg("turntable", "boolean", "rotate while playback runs"),
            arg("yaw", "number", "base rotation in degrees"),
            arg("scale", "number", "uniform preview scale in 0.01..100"),
            arg("step", "integer", "signed source-frame step; pauses unless playing=true"),
            arg("close", "boolean", "return to the preserved game"),
        ],
        run: crate::creature_preview_tools::t_creature_preview,
    },
    Tool {
        name: "creature_status",
        help: "Read this session's build jobs without waiting: queued, building, ready (saved, unpublished), published (revision, diff, timings, warnings, feedback ticket), failed or superseded. No args lists recent jobs, authored assets and the preview.",
        args: &[
            arg("job", "integer", "specific job id returned by creature_edit"),
            arg("name", "string", "filter jobs by creature name"),
        ],
        run: crate::creature_tools::t_creature_status,
    },
    Tool {
        name: "asset_spawn",
        help: "Place, list, move or remove object instances in the world. Edits to an asset refresh its placed copies.",
        args: &[
            arg("action", "string", "add, list (default), update or remove"),
            arg("name", "string", "asset name for add, or a list filter"),
            arg("id", "integer", "root entity id for update or remove"),
            arg("pos", "array", "world [x,y,z] in metres; required for add"),
            arg("yaw", "number", "rotation in degrees (default 0)"),
            arg("scale", "number", "uniform scale (default 1)"),
            arg("collide", "boolean", "collide with solid parts (default true)"),
            arg("room", "string|integer|null", "room key or id to save with; null for none"),
            arg("seed", "integer", "variant: chance, jitter, pick"),
            arg("roles", "object", "theme colours {\"$wall\":\"#5a6b7c\"}"),
            arg("params", "object", "family knobs {\"height\":70}; or name=NAME:preset"),
        ],
        run: crate::asset_preview_tools::t_asset_spawn,
    },
    Tool {
        name: "studio_status",
        help: "The active studio, and whether a live edit's frame was drawn (ticket from its feedback). Cheap: no image.",
        args: &[arg("ticket", "integer", "edit ticket from a live edit (default: the latest)")],
        run: crate::live_feedback::t_studio_status,
    },
    Tool {
        name: "level",
        help: "Shardfall levels: depth= says what a depth is (name, theme, mechanics, boss, monster level; to= a range); no args: the live level (features with positions and state, spots, exit).",
        args: &[
            arg("depth", "integer", "a depth to describe (1-12 designed, then endless)"),
            arg("to", "integer", "describe depth..to"),
            arg("rooms", "boolean", "its rooms: role, shape, centre, size"),
        ],
        run: crate::game_tools::t_level,
    },
    Tool {
        name: "levelmap",
        help: "Top-down PNG map of a level: the current one, or a fresh one built for depth= (and seed=). Rooms, corridors, every mechanic's pieces, monster packs, the boss, exit and portal.",
        args: &[
            arg("depth", "integer", "build this depth (default: the level being played)"),
            arg("seed", "integer", "layout seed for depth= (default 1)"),
            arg("size", "integer", "image size in pixels (default 900)"),
            arg("nav", "boolean", "overlay the navigation grid and the planned way to the exit"),
            arg("out", "string", "PNG path"),
        ],
        run: crate::game_tools::t_levelmap,
    },
    Tool {
        name: "go",
        help: "Travel at once: place=town|arena|lab|level (depth= for levels; unlocks the waypoint).",
        args: &[
            arg("place", "string", "town | arena | lab | level"),
            arg("depth", "integer", "depth for place=level"),
            arg("omen", "string", "the omen over it: a key of game/omens.toml"),
        ],
        run: crate::game_tools::t_go,
    },
    Tool {
        name: "goto_feature",
        help: "Put the hero next to a level feature: kind=shrine|keg|spikes|gate|wind|totem|lava|ice|crumble|well|chest|bubble|exit|portal (n= picks which one).",
        args: &[
            arg("kind", "string", "feature kind"),
            arg("n", "integer", "which one (default 0)"),
            arg("offset", "array", "[x, y, z] from it (default [0, 0, 3])"),
        ],
        run: crate::game_tools::t_goto_feature,
    },
    // ---- agent tools for building and judging content (agent_tools.rs)
    Tool {
        name: "see",
        help: "Screenshot with numbered marks on what matters (monsters, hero, townsfolk, loot, spots, level pieces; named objects outside the game) and a legend: each mark's kind, name, rarity, life, distance, position.",
        args: &[
            arg("width", "integer", "default 1280"),
            arg("height", "integer", "default 720"),
            arg("max", "integer", "at most this many marks, nearest first (default 40)"),
            arg(
                "only",
                "string",
                "comma list of kinds: monster,boss,hero,townsfolk,loot,spot,feature,totem,keg,character,object",
            ),
            arg("out", "string", "PNG path"),
        ],
        run: crate::agent_tools::t_see,
    },
    Tool {
        name: "campaign",
        help: "Balance pass: the bot plays down the levels (from= a depth, to= the last) for up to seconds= of game time, reporting each level (minutes, kills, deaths, damage taken, hero level in/out, gold) and what hurt and felled the hero.",
        args: &[
            arg("from", "integer", "start at this depth (default: where the hero is)"),
            arg("to", "integer", "stop after this depth (default 12)"),
            arg("seconds", "number", "game seconds at most (default 1800)"),
            arg("hero_level", "integer", "set the hero's level first"),
            arg("wall", "number", "stop after this many real seconds and report (default 300)"),
            arg("omens", "boolean", "the bot takes an outer way down wherever there is one"),
            arg("town", "boolean", "false: it never goes to town to sell, buy, brew"),
        ],
        run: crate::agent_tools::t_campaign,
    },
    Tool {
        name: "theme_swatch",
        help: "PNG of every level theme's palette (floor, wall, pillar, accent, light, sky); depths=13-20 adds the blended palettes of those endless depths.",
        args: &[arg("depths", "string", "a range of endless depths, e.g. 13-20"), arg("out", "string", "PNG path")],
        run: crate::agent_tools::t_theme_swatch,
    },
    Tool {
        name: "look",
        help: "Looks and filter presets: name= a whole look, section= with preset= / on= / enabled=, reset=true, compare=0.5 (filters on the right only). bench=all or a list of looks renders each. No args lists them.",
        args: &[
            arg("name", "string", "a whole look (e.g. Pixel heroes, HD-2D, Game Boy world)"),
            arg("section", "string", "pixel, shading, outlines, palette, grading, scanlines, grain, screen, glow"),
            arg("preset", "string", "a preset of that section (e.g. Chunky, Ink, Game Boy, Noir)"),
            arg("on", "string", "where it applies: all, objects (characters, objects), environment"),
            arg("enabled", "boolean", "on, or back to the scene's own (false)"),
            arg("reset", "boolean", "switch every section off"),
            arg("compare", "number", "filters only right of this screen fraction (0 = whole screen)"),
            arg("bench", "string", "all, or a comma list of looks (plus scene, current) to render side by side"),
            arg("columns", "integer", "bench tiles per row (default 3)"),
            arg("width", "integer", "bench tile width (default 400)"),
            arg("height", "integer", "bench tile height (default 225)"),
            arg("out", "string", "bench PNG path"),
        ],
        run: crate::agent_tools::t_look,
    },
];

/// `kind=` routing for the shared asset tools: (tool, kind, the tool that serves it). A new
/// asset kind adds rows here, not a new top-level tool.
pub const KIND_ROUTES: &[(&str, &str, &str)] = &[
    ("assets", "prop", "assets"),
    ("asset_edit", "prop", "asset_edit"),
    ("asset_preview", "prop", "asset_preview"),
    ("assets", "creature", "creatures"),
    ("asset_edit", "creature", "creature_edit"),
    ("asset_preview", "creature", "creature_preview"),
    ("assets", "material", "materials"),
    ("assets", "clip", "clip_find"),
    ("asset_edit", "material", "material_edit"),
    ("asset_preview", "material", "material_preview"),
];

/// The kinds a shared asset tool serves.
pub fn kinds(tool: &str) -> Vec<&'static str> {
    KIND_ROUTES.iter().filter(|(t, _, _)| *t == tool).map(|(_, kind, _)| *kind).collect()
}

pub fn find(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.name == name)
}

pub fn call(session: &mut Session, name: &str, args: &Args) -> Result<Output> {
    crate::warnings::listen();
    crate::warnings::attach(run(session, name, args))
}

fn run(session: &mut Session, name: &str, args: &Args) -> Result<Output> {
    let original = find(name).ok_or_else(|| {
        let fix = pav_core::issue::suggestion(name, TOOLS.iter().map(|t| t.name)).unwrap_or_else(|| "try `help`".into());
        anyhow!("unknown tool \"{name}\" — {fix}")
    })?;
    let generic = KIND_ROUTES.iter().any(|(tool, _, _)| *tool == name);
    // (The shared asset tools' arguments go by kind and action: they check their own.)
    if !generic {
        known(original, args)?;
    }
    let kind = if generic { crate::preview_tools::opt_text(args, "kind")?.unwrap_or("prop") } else { "prop" };
    let target = if generic {
        let kinds = kinds(name);
        let route = KIND_ROUTES.iter().find(|(tool, k, _)| *tool == name && *k == kind);
        let Some((_, _, target)) = route else {
            bail!(
                "{}",
                pav_core::issue::Issue::error("kind", pav_core::issue::Code::UnknownValue, format!("unknown kind \"{kind}\""))
                    .expected(kinds.join(", "))
                    .maybe_fix(pav_core::issue::suggestion(kind, kinds.iter().copied()))
            )
        };
        *target
    } else {
        name
    };
    let routed = generic.then(|| {
        let mut routed = args.clone();
        routed.remove("kind");
        routed
    });
    let args = routed.as_ref().unwrap_or(args);
    let name = target;
    // Kinds served by functions without a tool entry of their own.
    let run = match name {
        "creatures" => crate::creature_tools::t_creatures,
        "materials" => crate::material_tools::t_materials,
        "clip_find" => crate::anim_tools::t_clip_find,
        "material_edit" => crate::material_tools::t_material_edit,
        "material_preview" => crate::material_tools::t_material_preview,
        _ => find(name).unwrap_or(original).run,
    };
    perform(session, name, args, run)
}

/// A mistyped argument says so: left out in silence, the answer would be to another question.
fn known(tool: &Tool, args: &Args) -> Result<()> {
    use pav_core::issue::{Code, Issue, suggestion};
    let names: Vec<&str> = tool.args.iter().map(|a| a.name).collect();
    let Some(key) = args.keys().find(|k| !names.contains(&k.as_str())) else { return Ok(()) };
    let issue = Issue::error(key.as_str(), Code::UnknownKey, "unknown argument");
    let issue = if names.is_empty() { issue.expected("none") } else { issue.expected(names.join(", ")) };
    // (One-shot calls set their session up with these.)
    let setup = ["scene", "seed", "ticks"].contains(&key.as_str());
    let fix = setup.then(|| "in a session, `load scene=.. seed=..` and `step ticks=..` first".to_string());
    bail!("{}", issue.maybe_fix(fix.or_else(|| suggestion(key, names.iter().copied()))))
}

/// The studios' own tools: what a window in a browser can ask for. (Naming `TOOLS` there would put
/// every tool an agent has into the page, a fifth of it.)
pub fn call_studio(session: &mut Session, name: &str, args: &Args) -> Result<Output> {
    let run = match name {
        "anim_edit" => crate::animation_tools::t_anim_edit,
        "anim_preview" => crate::preview_tools::t_anim_preview,
        "asset_edit" => crate::asset_tools::t_asset_edit,
        "asset_preview" => crate::asset_preview_tools::t_asset_preview,
        "creature_edit" => crate::creature_tools::t_creature_edit,
        "creature_preview" => crate::creature_preview_tools::t_creature_preview,
        _ => bail!("\"{name}\" is not a studio's tool"),
    };
    perform(session, name, args, run)
}

fn perform(session: &mut Session, name: &str, args: &Args, run: fn(&mut Session, &Args) -> Result<Output>) -> Result<Output> {
    // Headless sessions also adopt completions. A live app polls on its frame loop; this
    // hook covers an agent's immediate status/capture after completion without a frame gap.
    crate::creature_tools::poll(session);
    // Native live calls get a ticket only after successful validation and application.
    // The app acknowledges it after drawing; never wait here on the simulation thread.
    let started = session.feedback.as_ref().filter(|_| crate::live_feedback::changes_studio(name, args)).map(|_| Instant::now());
    let mut output = crate::panics::guard(session, |session| run(session, args))?;
    session.sim.touch();
    let value = match &mut output {
        Output::Json(value) => value,
        Output::Image { meta, .. } => meta,
    };
    crate::reply::tidy(value);
    if let (Some(shared), Some(started)) = (&session.feedback, started) {
        if let Ok(mut feedback) = shared.lock() {
            let note = feedback.accepted(name, started);
            session.sim.live_edit_ticket = note["ticket"].as_u64().unwrap_or_default();
            if let Some(object) = value.as_object_mut() {
                object.insert("feedback".into(), note);
            }
        }
    }
    Ok(output)
}

/// JSON schema for a tool's arguments (for MCP).
pub fn schema(t: &Tool) -> Value {
    let mut props = Map::new();
    for a in t.args {
        let kind = if a.kind.contains('|') { json!(a.kind.split('|').collect::<Vec<_>>()) } else { json!(a.kind) };
        props.insert(a.name.into(), json!({ "type": kind, "description": a.help }));
    }
    let creature_alias = match t.name {
        "asset_edit" => Some("creature_edit"),
        "asset_preview" => Some("creature_preview"),
        _ => None,
    };
    if let Some(alias) = creature_alias {
        for a in find(alias).unwrap().args {
            props.entry(a.name.to_owned()).or_insert_with(|| json!({"type":a.kind,"description":"kind=creature only"}));
        }
    }
    let mut schema = json!({ "type": "object", "properties": props });
    let actions: &[&str] = match t.name {
        "asset_edit" => {
            &["create", "copy", "inspect", "check", "patch", "surface", "replace", "undo", "redo", "rebuild", "schema"]
        }
        "creature_edit" => &["create", "copy", "inspect", "patch", "surface", "replace", "undo", "redo", "rebuild"],
        "asset_preview" | "creature_preview" => &["status", "open", "fit", "close", "play", "pause", "restart", "pose"],
        "asset_spawn" => &["add", "list", "update", "remove"],
        _ => &[],
    };
    if !actions.is_empty() {
        schema["properties"]["action"]["enum"] = json!(actions);
    }
    if matches!(
        t.name,
        "assets"
            | "asset_edit"
            | "asset_preview"
            | "asset_spawn"
            | "studio_status"
            | "creature_catalog"
            | "creature_edit"
            | "creature_preview"
            | "creature_status"
    ) {
        schema["additionalProperties"] = json!(false);
    }
    if t.name == "asset_edit" {
        // Prop ops, plus one item that lets kind=creature batches through to creature_edit.
        schema["properties"]["ops"]["items"] = json!({"oneOf":[
            {"type":"object","required":["op","part","fields"],"additionalProperties":false,
             "properties":{"op":{"const":"set"},"part":{"type":"string"},"fields":{"type":"object"}}},
            {"type":"object","required":["op","part","value"],"additionalProperties":false,
             "properties":{"op":{"const":"add"},"part":{"type":"string"},"value":{"type":"object"}}},
            {"type":"object","required":["op","part"],"additionalProperties":false,
             "properties":{"op":{"const":"remove"},"part":{"type":"string"}}},
            {"type":"object","required":["op","path"],"description":"kind=creature only: a creature_edit op"},
            {"type":"object","required":["op"],"description":"kind=material"}
        ]});
    }
    if matches!(t.name, "asset_edit" | "creature_edit") {
        schema["properties"]["quality"]["enum"] = json!(["low", "medium", "high"]);
    }
    if t.name == "creature_edit" {
        let creature_ops = json!({"oneOf":[
            {"type":"object","required":["op","path","value"],"additionalProperties":false,
             "properties":{"op":{"enum":["set","add"]},"path":{"type":"string"},"value":{}}},
            {"type":"object","required":["op","path"],"additionalProperties":false,
             "properties":{"op":{"const":"remove"},"path":{"type":"string"}}},
            {"type":"object","required":["op","path"],"additionalProperties":false,
             "properties":{"op":{"const":"mirror"},"path":{"type":"string"},"side":{"enum":["left","right","center","both"]}}},
            {"type":"object","required":["op","path","by"],"additionalProperties":false,
             "properties":{"op":{"const":"scale"},"path":{"type":"string"},"by":{"type":"number","exclusiveMinimum":0}}}
        ]});
        schema["properties"]["ops"]["items"] = creature_ops;
    }
    if KIND_ROUTES.iter().any(|(tool, _, _)| *tool == t.name) {
        schema["properties"]["kind"]["enum"] = json!(kinds(t.name));
    }
    if t.name == "asset_preview" {
        schema["properties"]["views"]["type"] = json!(["boolean", "array"]);
        schema["properties"]["views"]["items"] = json!({"type":["string", "number"]});
        schema["properties"]["elevation"]["type"] = json!(["number", "string"]);
    }
    if t.name == "asset_spawn" {
        schema["properties"]["pos"]["items"] = json!({"type":"number"});
        schema["properties"]["pos"]["minItems"] = json!(3);
        schema["properties"]["pos"]["maxItems"] = json!(3);
    }
    schema
}

pub(crate) fn get_u64(a: &Args, k: &str, default: u64) -> Result<u64> {
    match a.get(k) {
        None => Ok(default),
        Some(v) => v
            .as_u64()
            .or_else(|| v.as_f64().map(|f| f as u64))
            .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
            .ok_or_else(|| anyhow!("argument '{k}' must be a non-negative integer")),
    }
}

pub(crate) fn get_str<'a>(a: &'a Args, k: &str) -> Option<&'a str> {
    a.get(k).and_then(|v| v.as_str())
}

pub(crate) fn get_f32(a: &Args, k: &str, default: f32) -> Result<f32> {
    match a.get(k) {
        None => Ok(default),
        Some(v) => v
            .as_f64()
            .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
            .map(|f| f as f32)
            .ok_or_else(|| anyhow!("argument '{k}' must be a number")),
    }
}

pub(crate) fn get_bool(a: &Args, k: &str, default: bool) -> Result<bool> {
    match a.get(k) {
        None => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(v) => match v.as_str().or_else(|| v.as_u64().map(|n| if n == 0 { "false" } else { "true" })) {
            Some("true" | "yes" | "1" | "on") => Ok(true),
            Some("false" | "no" | "0" | "off") => Ok(false),
            _ => Err(anyhow!("argument '{k}' must be true or false")),
        },
    }
}

fn t_scenes(_: &mut Session, _: &Args) -> Result<Output> {
    Ok(Output::Json(json!({
        "scenes": pav_core::scenes::SCENES.iter().map(|(n, d)| json!({"name": n, "about": d})).collect::<Vec<_>>(),
        "games": pav_core::games::GAMES.iter().map(|g| json!({"name": g.key, "about": g.about})).collect::<Vec<_>>(),
        "standalone_rooms": pav_core::scenes::names()
            .into_iter()
            .filter(|n| !pav_core::scenes::SCENES.iter().any(|s| s.0 == n) && pav_core::games::find(n).is_none())
            .collect::<Vec<_>>(),
    })))
}

fn t_load(s: &mut Session, a: &Args) -> Result<Output> {
    let scene = get_str(a, "scene").unwrap_or("test");
    let seed = get_u64(a, "seed", 1)?;
    s.go(scene, seed)?;
    t_status(s, a)
}

fn t_step(s: &mut Session, a: &Args) -> Result<Output> {
    let n = get_u64(a, "ticks", 1)?;
    let t = Instant::now();
    s.step(n);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    let mut st = status(s);
    st["elapsed_ms"] = json!((ms * 100.0).round() / 100.0);
    Ok(Output::Json(st))
}

fn status(s: &Session) -> Value {
    json!({
        "scene": s.sim.state.scene,
        "tick": s.sim.state.tick,
        "time": (s.sim.time() * 1000.0).round() / 1000.0,
        "tick_rate": s.sim.config.tick_rate.hz(),
        "entities": s.sim.state.entities.len(),
        "blocks": s.sim.state.statics.block_count(),
        "projectiles": s.sim.state.projectiles.list.len(),
        "hash": format!("{:016x}", s.sim.state_hash()),
    })
}

fn t_status(s: &mut Session, _: &Args) -> Result<Output> {
    Ok(Output::Json(status(s)))
}

fn t_lines(_: &mut Session, a: &Args) -> Result<Output> {
    if let Some(code) = get_str(a, "lang") {
        pav_core::lines::set_language(code);
    }
    let book = pav_core::lines::book();
    let mut out = json!({
        "language": pav_core::lines::language(),
        "own": book.language,
        "available": pav_core::lines::available(),
        "lines": book.lines.len(),
    });
    if let Some(id) = get_str(a, "id") {
        out["line"] = json!(pav_core::lines::logical(id, &[]));
    }
    if let Some(path) = get_str(a, "out") {
        std::fs::write(path, book.to_block())?;
        out["wrote"] = json!(path);
    }
    Ok(Output::Json(out))
}

fn t_entities(s: &mut Session, a: &Args) -> Result<Output> {
    let filter = get_str(a, "name").unwrap_or("");
    let list: Vec<Value> = s
        .sim
        .state
        .entities
        .iter()
        .filter(|e| e.name.contains(filter))
        .map(|e| {
            let p = e.pos;
            json!({"id": e.id.0, "name": e.name, "pos": [round3(p.x), round3(p.y), round3(p.z)], "body": e.body_kind})
        })
        .collect();
    Ok(Output::Json(json!(list)))
}

pub(crate) fn round3(x: f32) -> f64 {
    (x as f64 * 1000.0).round() / 1000.0
}

fn t_params(s: &mut Session, a: &Args) -> Result<Output> {
    let prefix = get_str(a, "prefix").unwrap_or("").to_string();
    let list: Vec<_> = params::list(&mut s.params()).into_iter().filter(|p| p.path.starts_with(&prefix)).collect();
    Ok(Output::Json(serde_json::to_value(list)?))
}

/// Parses CLI text into the most natural JSON value.
pub fn parse_value(v: &Value) -> ParamValue {
    match v {
        Value::Bool(b) => ParamValue::Bool(*b),
        Value::Number(n) => ParamValue::Float(n.as_f64().unwrap_or(0.0)),
        Value::String(t) => match serde_json::from_str::<Value>(t) {
            Ok(Value::Bool(b)) => ParamValue::Bool(b),
            Ok(Value::Number(n)) => ParamValue::Float(n.as_f64().unwrap_or(0.0)),
            _ => ParamValue::Text(t.clone()),
        },
        other => ParamValue::Text(other.to_string()),
    }
}

fn t_set(s: &mut Session, a: &Args) -> Result<Output> {
    let path = get_str(a, "path").context("missing 'path'")?.to_string();
    let value = a.get("value").context("missing 'value'")?;
    params::set(&mut s.params(), &path, parse_value(value)).map_err(|e| anyhow!(e))?;
    let now = params::get(&mut s.params(), &path);
    if let (Some(key), Some(v)) = (path.strip_prefix("view."), &now) {
        s.view_set.insert(key.into(), v.clone());
    }
    Ok(Output::Json(json!({ "path": path, "value": now })))
}

fn t_camera(s: &mut Session, a: &Args) -> Result<Output> {
    let presets = pav_view::CameraParams::PRESETS;
    let point = |key: &str| -> Result<Option<glam::Vec3>> {
        match vec_arg(a, key)? {
            None => Ok(None),
            Some(v) if v.len() == 3 => Ok(Some(glam::Vec3::new(v[0], v[1], v[2]))),
            Some(_) => bail!("{key} is a point [x, y, z]"),
        }
    };
    if let Some(eye) = point("eye")? {
        let at = point("at")?.unwrap_or(s.sim.state.focus);
        let c =
            pav_core::games::screen::Camera { fov: get_f32(a, "fov", 60.0)?, ..pav_core::games::screen::Camera::new(eye, at) };
        s.free_camera = Some(c);
        s.sync_camera();
        return Ok(Output::Json(json!({ "eye": eye.to_array(), "at": at.to_array(), "fov": c.fov })));
    }
    s.play_camera();
    match get_str(a, "preset") {
        None => Ok(Output::Json(json!(presets.iter().map(|p| p.0).collect::<Vec<_>>()))),
        // (The one the player has here, of a room or a game.)
        Some("default") => Ok(Output::Json(json!({ "preset": "the place's own", "camera": s.camera.params }))),
        Some(name) => {
            let p = presets.iter().find(|p| p.0.starts_with(name)).ok_or_else(|| anyhow!("unknown preset '{name}'"))?;
            s.camera.params = (p.1)();
            s.preset = true;
            s.sync_camera();
            Ok(Output::Json(json!({ "preset": p.0 })))
        }
    }
}

/// What the last frame cost to draw (main pass), from the renderer's own counters.
pub(crate) fn render_stats(s: &mut Session) -> Result<Value> {
    let st = s.gpu()?.renderer.stats;
    Ok(json!({
        "triangles": st.triangles, "batches": st.batches, "mesh_instances": st.mesh_instances,
        "sdf": st.sdf_instances, "lights": st.lights, "materials": st.materials,
        "custom_meshes": st.custom_meshes, "mesh_kb": st.mesh_bytes.div_ceil(1024), "draw_calls": st.draw_calls,
    }))
}

fn t_capture(s: &mut Session, a: &Args) -> Result<Output> {
    let w = get_u64(a, "width", 960)? as u32;
    let h = get_u64(a, "height", 540)? as u32;
    if w == 0 || h == 0 || w > 8192 || h > 8192 {
        bail!("width/height must be 1..8192");
    }
    let stats = match a.get("stats") {
        None | Some(Value::Bool(false)) => None,
        Some(Value::Bool(true)) => Some(false),
        Some(value) => match value.as_str() {
            Some("true") => Some(false),
            Some("false") => None,
            Some("only") => Some(true),
            _ => bail!("stats is true or only"),
        },
    };
    let path = PathBuf::from(get_str(a, "out").map(String::from).unwrap_or(format!("out/capture-{}.png", s.sim.state.tick)));
    let t = Instant::now();
    let ui = get_bool(a, "ui", crate::session::has_ui(&s.sim.frame()))?;
    let rgba = if ui { s.render_ui(w, h, Default::default())?.0 } else { s.render(w, h)? };
    if stats == Some(true) {
        let mut reply = render_stats(s)?;
        reply["render_ms"] = json!(t.elapsed().as_millis());
        return Ok(Output::Json(reply));
    }
    let png = pav_render::capture::encode_png(w, h, &rgba)?;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, &png)?;
    let mut meta =
        json!({ "path": path, "width": w, "height": h, "tick": s.sim.state.tick, "render_ms": t.elapsed().as_millis() });
    if stats.is_some() {
        meta["stats"] = render_stats(s)?;
    }
    // (As `ui device=` left it, wherever the session has gone since.)
    if ui && s.ui.device != pav_ui::Device::KeyboardMouse {
        meta["device"] = json!(s.ui.device.name());
    }
    Ok(Output::Image { png, path: Some(path), meta })
}

fn t_bench(s: &mut Session, a: &Args) -> Result<Output> {
    let frames = get_u64(a, "frames", 0)?;
    let n = if frames > 0 { frames } else { get_u64(a, "ticks", 600)?.max(1) };
    let profile = get_bool(a, "profile", false)?;
    let mut bot = get_bool(a, "bot", false)?.then(crate::game_tools::BotPlayer::default);
    let (w, h) = (get_u64(a, "width", 1280)?.clamp(16, 7680) as u32, get_u64(a, "height", 720)?.clamp(16, 4320) as u32);
    if frames > 0 {
        // The first frames compile pipelines and fill caches: not counted.
        s.draw_frames(5, w, h, bot.as_mut())?;
    }
    if profile || frames > 0 {
        pav_core::prof::start();
    }
    let t = Instant::now();
    let mut drawn = None;
    if frames > 0 {
        drawn = Some(s.draw_frames(frames, w, h, bot.as_mut())?);
    } else if let Some(bot) = &mut bot {
        for _ in 0..n {
            bot.step(s);
        }
        s.keep_events();
        s.sync_camera();
    } else {
        s.step(n);
    }
    let secs = t.elapsed().as_secs_f64();
    let mut out = json!({
        "ticks": n,
        "seconds": (secs * 1000.0).round() / 1000.0,
        "ticks_per_second": (n as f64 / secs).round(),
        "realtime_factor": ((n as f64 / s.sim.config.tick_rate.hz() as f64) / secs * 10.0).round() / 10.0,
        "entities": s.sim.state.entities.len(),
    });
    if profile || frames > 0 {
        // ("a.b" is part of phase a, or of drawing: `draw.*`.)
        let rows = pav_core::prof::stop();
        let per = |x: f64| (x / n as f64 * 1000.0).round() / 1000.0;
        let ms = |want: &str| rows.iter().filter(|r| r.0.starts_with(want)).map(|r| r.1).sum::<f64>();
        out["ms_per_tick"] = json!(per(secs * 1000.0 - ms("draw.")));
        if let Some(d) = drawn {
            out["frame"] = json!({
                "ms": per(ms("draw.")), "cpu_ms": per(ms("draw.") - ms("draw.gpu")), "size": [w, h],
                "meshes": d.mesh_instances, "sdf": d.sdf_instances, "draw_calls": d.draw_calls, "triangles": d.triangles,
                "lights": d.lights,
            });
        }
        let rows = rows.iter().map(|(name, ms, calls)| (name.to_string(), json!([per(*ms), per(*calls as f64)])));
        out["phases"] = rows.collect::<serde_json::Map<_, _>>().into();
    }
    Ok(Output::Json(out))
}

fn t_gpu(s: &mut Session, _: &Args) -> Result<Output> {
    let g = s.gpu()?;
    Ok(Output::Json(json!({ "adapter": pav_render::gpu::describe(&g.headless.adapter.get_info()) })))
}

pub(crate) fn vec_arg(a: &Args, k: &str) -> Result<Option<Vec<f32>>> {
    match a.get(k) {
        None => Ok(None),
        Some(Value::Array(v)) => Ok(Some(v.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect())),
        Some(Value::String(t)) => Ok(Some(
            t.trim_matches(|c| c == '[' || c == ']')
                .split(',')
                .map(|x| x.trim().parse::<f32>())
                .collect::<Result<_, _>>()
                .map_err(|_| anyhow!("argument '{k}' must be numbers like [1, 2]"))?,
        )),
        Some(Value::Number(n)) => Ok(Some(vec![n.as_f64().unwrap_or(0.0) as f32])),
        _ => bail!("argument '{k}' must be an array of numbers"),
    }
}

fn buttons_arg(a: &Args, k: &str) -> Result<u32> {
    let Some(t) = get_str(a, k) else { return Ok(0) };
    let mut b = 0;
    for name in t.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        b |= pav_core::input::buttons::from_name(name).ok_or_else(|| anyhow!("unknown button '{name}'"))?;
    }
    Ok(b)
}

pub fn player_json(s: &Session) -> Value {
    let Some(p) = s.sim.player() else { return json!(null) };
    let Some(ch) = p.character.as_ref() else {
        // A game where nobody walks: the player points.
        let note = "nobody walks here: the player points (`play take=..`, `ui click=[x,y]`; `play` tells how it stands)";
        return json!({ "id": p.id.0, "points": true, "note": note, "tick": s.sim.state.tick });
    };
    let feet = p.pos - glam::Vec3::Y * ch.height() * 0.5;
    // The vehicle being driven: its name, speed and heading (0 = +Z/south, 90 = +X/east), and a
    // car's gear (-1 reverse, 1-5) with how far through the gear's band of speeds it is (0-1).
    let riding = ch.riding.and_then(|id| s.sim.state.entities.get(id)).map(|v| {
        let body = v.body.and_then(|b| s.sim.state.physics.bodies.get(b));
        let vel = body.map(|b| b.linvel()).unwrap_or_default();
        let fwd = body.map(|b| *b.rotation() * glam::Vec3::Z).unwrap_or(glam::Vec3::Z);
        let gearbox = v.vehicle.as_ref().filter(|x| x.def.kind == pav_core::vehicle::VehicleKind::Car).map(|x| x.gearbox);
        json!({
            "id": v.id.0,
            "name": v.name,
            "pos": [round3(v.pos.x), round3(v.pos.y), round3(v.pos.z)],
            "vel": [round3(vel.x), round3(vel.y), round3(vel.z)],
            "speed": round3(vel.length()),
            "heading_deg": round3(fwd.x.atan2(fwd.z).to_degrees()),
            "gear": gearbox.map(|g| g.gear),
            "rpm": gearbox.map(|g| round3(g.rpm)),
        })
    });
    json!({
        "riding": riding,
        "id": p.id.0,
        "feet": [round3(feet.x), round3(feet.y), round3(feet.z)],
        "vel": [round3(ch.vel.x), round3(ch.vel.y), round3(ch.vel.z)],
        "grounded": ch.grounded,
        "posture": pav_core::params::ChoiceParam::name(ch.posture),
        "climbing": ch.climbing.is_some(),
        "hanging": ch.hang.map(|h| h.climb >= 0.0).map(|c| if c { "climbing up" } else { "hanging" }),
        "swimming": ch.swimming,
        "water_depth": round3(ch.water_depth),
        "rolling": ch.roll > 0.0,
        "stunned": ch.stun > 0.0,
        "model": pav_core::params::ChoiceParam::name(s.sim.config.movement.model),
        "facing_deg": round3(ch.facing.to_degrees()),
        "tick": s.sim.state.tick,
    })
}

fn t_player(s: &mut Session, _: &Args) -> Result<Output> {
    Ok(Output::Json(player_json(s)))
}

fn t_input(s: &mut Session, a: &Args) -> Result<Output> {
    let mv = vec_arg(a, "move")?.unwrap_or_default();
    let dir = glam::Vec2::new(mv.first().copied().unwrap_or(0.0), mv.get(1).copied().unwrap_or(0.0));
    let held = buttons_arg(a, "hold")?;
    let press = buttons_arg(a, "press")?;
    let aim = vec_arg(a, "aim")?.filter(|v| v.len() == 3).map(|v| glam::Vec3::new(v[0], v[1], v[2]));
    let n = get_u64(a, "ticks", 1)?.max(1);
    let list = |key: &str, len: usize| -> Result<Vec<f32>> {
        let v = vec_arg(a, key)?.unwrap_or_else(|| vec![0.0; len]);
        if v.len() != len {
            bail!("{key} takes {len} numbers");
        }
        Ok(v)
    };
    let (look, sticks, triggers) = (list("look", 2)?, list("sticks", 4)?, list("triggers", 2)?);
    let raw = pav_core::input::Raw {
        left: if a.contains_key("sticks") { glam::Vec2::new(sticks[0], sticks[1]) } else { glam::Vec2::new(dir.x, -dir.y) },
        right: glam::Vec2::new(sticks[2], sticks[3]),
        triggers: glam::Vec2::new(triggers[0], triggers[1]),
        look: glam::Vec2::new(look[0], look[1]),
        menu: get_bool(a, "menu", false)?,
        ..Default::default()
    };
    let mut f = pav_core::InputFrame {
        move_dir: dir.clamp_length_max(1.0),
        aim,
        held: held | press,
        pressed: press,
        raw,
        ..Default::default()
    };
    // (The first input ends the title.)
    s.title(false);
    let mut used = None;
    let seat = crate::play_tools::seat(s, a)?;
    for _ in 0..n {
        crate::play_tools::step_as(s, seat, &f);
        s.sync_camera();
        used = s.station(f.pressed & pav_core::input::buttons::INTERACT != 0)?.or(used);
        f.held = held;
        f.spend();
    }
    // (What another does goes on until they are told otherwise.)
    seat.into_iter().for_each(|n| s.sim.steer(n, Default::default()));
    s.keep_events();
    let mut out = player_json(s);
    if let Some(key) = used {
        // What was used on the plaza, and where that led (a studio or a panel is the window's).
        (out["station"], out["scene"]) = (json!(key), json!(s.sim.state.scene));
    }
    Ok(Output::Json(out))
}

fn t_spawn(s: &mut Session, a: &Args) -> Result<Output> {
    use pav_core::{BodyKind, Color, Shape, Spawn, Visual};
    let size = vec_arg(a, "size")?.unwrap_or_default();
    let g = |i: usize, d: f32| size.get(i).copied().unwrap_or(d);
    let shape = match get_str(a, "shape").unwrap_or("box") {
        "box" => Shape::Box { half: glam::Vec3::new(g(0, 0.4), g(1, g(0, 0.4)), g(2, g(0, 0.4))) },
        "rounded_box" => Shape::RoundedBox { half: glam::Vec3::new(g(0, 0.4), g(1, g(0, 0.4)), g(2, g(0, 0.4))), radius: 0.1 },
        "sphere" => Shape::Sphere { radius: g(0, 0.4) },
        "capsule" => Shape::Capsule { half_height: g(0, 0.3), radius: g(1, 0.25) },
        "cylinder" => Shape::Cylinder { half_height: g(0, 0.4), radius: g(1, 0.3) },
        other => bail!("unknown shape '{other}'"),
    };
    let pos = vec_arg(a, "pos")?.filter(|v| v.len() == 3).map(|v| glam::Vec3::new(v[0], v[1], v[2]));
    let pos = pos.unwrap_or_else(|| s.sim.state.focus + glam::Vec3::new(0.0, 3.0, 0.0));
    let body = match get_str(a, "body").unwrap_or("dynamic") {
        "dynamic" => BodyKind::Dynamic,
        "fixed" => BodyKind::Fixed,
        "kinematic" => BodyKind::Kinematic,
        "none" => BodyKind::None,
        other => bail!("unknown body '{other}'"),
    };
    let color = Color::try_hex(get_str(a, "color").unwrap_or("#e8704a")).context("color must be #rrggbb")?;
    let id = s.sim.spawn(Spawn::new(get_str(a, "name").unwrap_or("prop"), pos).visual(Visual::new(shape, color)).body(body));
    Ok(Output::Json(json!({ "id": id.0 })))
}

fn t_despawn(s: &mut Session, a: &Args) -> Result<Output> {
    let id = pav_core::EntityId(get_u64(a, "id", 0)? as u32);
    Ok(Output::Json(json!({ "removed": s.sim.despawn(id) })))
}

fn t_teleport(s: &mut Session, a: &Args) -> Result<Output> {
    let id = match a.get("id") {
        Some(_) => pav_core::EntityId(get_u64(a, "id", 0)? as u32),
        None => s.sim.state.player.context("no player")?,
    };
    let p = vec_arg(a, "pos")?.filter(|v| v.len() == 3).context("pos must be [x, y, z]")?;
    let ok = s.sim.set_position(id, glam::Vec3::new(p[0], p[1], p[2]));
    Ok(Output::Json(json!({ "moved": ok })))
}

fn t_rewind(s: &mut Session, a: &Args) -> Result<Output> {
    let now = s.sim.state.tick;
    let target = match (a.get("tick"), a.get("ticks")) {
        (Some(_), _) => get_u64(a, "tick", now)?,
        (None, Some(_)) => now.saturating_sub(get_u64(a, "ticks", 0)?),
        _ => bail!("give ticks=N (back) or tick=T"),
    };
    let oldest = s.sim.history.oldest_tick().unwrap_or(now);
    if !s.sim.rewind_to(target.max(oldest)) {
        bail!("nothing to rewind to");
    }
    s.sim.commit_rewind();
    let mut st = status(s);
    st["oldest_available"] = json!(oldest);
    Ok(Output::Json(st))
}

fn t_snap_save(s: &mut Session, a: &Args) -> Result<Output> {
    let path = get_str(a, "path").context("missing path")?;
    s.sim.save_state(std::path::Path::new(path))?;
    Ok(Output::Json(json!({ "saved": path, "tick": s.sim.state.tick })))
}

fn t_snap_load(s: &mut Session, a: &Args) -> Result<Output> {
    let path = get_str(a, "path").context("missing path")?;
    s.sim.load_state(std::path::Path::new(path))?;
    Ok(Output::Json(status(s)))
}

fn t_record_save(s: &mut Session, a: &Args) -> Result<Output> {
    let path = get_str(a, "path").context("missing path")?;
    let mut r = s.sim.recorded()?;
    // (The camera's and the look's settings go along, as they are now.)
    let all = pav_core::params::to_map(&mut s.params());
    for (k, v) in all {
        r.params.entry(k).or_insert(v);
    }
    if let Some(d) = std::path::Path::new(path).parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(path, serde_json::to_string(&r)?)?;
    // Played at once: what a tool did to the world behind its back (spawn, give...) isn't in it.
    let matches = r.final_hash.as_deref() == Some(&format!("{:016x}", pav_core::Sim::replay(&r)?.state_hash()));
    let mut out = json!({ "saved": path, "ticks": r.ticks(), "matches": matches });
    if !matches {
        let why = "the world was changed by more than inputs, settings and teleports (spawn, give, a level's file edited): snapshot_save after such a change, then snapshot_load it, and the recording starts there";
        out["warning"] = json!(why);
    }
    Ok(Output::Json(out))
}

fn t_replay(s: &mut Session, a: &Args) -> Result<Output> {
    let path = get_str(a, "path").context("missing path")?;
    let r: pav_core::history::Replay = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let gpu = s.gpu.take();
    *s = Session::new(&r.scene, r.seed)?;
    s.gpu = gpu;
    let mut look = r.params.clone();
    look.retain(|k, _| k.starts_with("camera.") || k.starts_with("view."));
    pav_core::params::apply_map(&mut s.params(), &look);
    let unknown: Vec<&String> = r.params.keys().filter(|k| pav_core::params::get(&mut s.params(), k).is_none()).collect();
    s.sim = pav_core::Sim::replay(&r)?;
    s.sync_camera();
    s.keep_events();
    let hash = format!("{:016x}", s.sim.state_hash());
    Ok(Output::Json(json!({
        "ticks": r.ticks(),
        "hash": hash,
        "expected": r.final_hash,
        "matches": r.final_hash.as_deref().map(|h| h == hash),
        "unknown_params": unknown,
    })))
}

fn slot_json(r: &pav_core::world::RoomSlot) -> Value {
    json!({
        "key": r.key,
        "name": r.def.name,
        "wing": r.def.wing,
        "built": r.built,
        "min": [round3(r.min.x), round3(r.min.z)],
        "max": [round3(r.max.x), round3(r.max.z)],
        "inside": [round3(r.inside.x), round3(r.inside.y), round3(r.inside.z)],
        "primary_device": r.def.primary_device,
        "movement_model": r.def.movement_model,
    })
}

fn t_rooms(s: &mut Session, _: &Args) -> Result<Output> {
    let w = &s.sim.state.world;
    Ok(Output::Json(json!({
        "rooms": w.rooms.iter().map(slot_json).collect::<Vec<_>>(),
        "current": w.current_room.and_then(|i| w.rooms.get(i as usize)).map(|r| r.key.clone()),
        "errors": w.errors,
    })))
}

fn t_room(s: &mut Session, a: &Args) -> Result<Output> {
    let w = &s.sim.state.world;
    let slot = match get_str(a, "key") {
        Some(k) => w.room(k).with_context(|| format!("no room '{k}'"))?,
        None => w.current_room.and_then(|i| w.rooms.get(i as usize)).context("the player is not in a room")?,
    };
    let mut v = slot_json(slot);
    v["about"] = json!(slot.def.about);
    v["try"] = json!(slot.def.try_list);
    v["params"] = serde_json::to_value(&slot.def.params)?;
    v["camera"] = serde_json::to_value(&slot.def.camera)?;
    if !slot.def.learn.is_empty() {
        v["learn"] = serde_json::to_value(&slot.def.learn)?;
    }
    let pads: Vec<Value> = slot.def.pads().into_iter().map(|(l, n)| json!({ "label": l, "note": n })).collect();
    if !pads.is_empty() {
        v["pads"] = json!(pads);
    }
    Ok(Output::Json(v))
}

/// The field guide: words (`term=`, `search=`), or every room's "ask for it" phrases.
fn t_guide(_s: &mut Session, a: &Args) -> Result<Output> {
    use pav_core::guide;
    let term_json = |t: &guide::Term| json!({ "key": t.key, "name": t.name, "text": t.text, "see": t.see });
    if let Some(k) = get_str(a, "term") {
        let t = guide::term(k).with_context(|| format!("no term '{k}' (try search=)"))?;
        return Ok(Output::Json(term_json(t)));
    }
    if let Some(q) = get_str(a, "search") {
        return Ok(Output::Json(json!(guide::search(q).into_iter().map(term_json).collect::<Vec<_>>())));
    }
    if a.get("asks").and_then(|v| v.as_bool()).unwrap_or(false) {
        let (defs, _) = pav_core::room::parse_all(&pav_core::room::load_sources(None));
        let rooms: Vec<Value> = defs
            .iter()
            .filter(|(_, d)| !d.learn.ask.is_empty())
            .map(|(k, d)| json!({ "room": k, "name": d.name, "ask": d.learn.ask }))
            .collect();
        return Ok(Output::Json(json!(rooms)));
    }
    Ok(Output::Json(json!({
        "terms": guide::terms().iter().map(|t| t.key.as_str()).collect::<Vec<_>>(),
        "hint": "term=<key> explains one, search=<text> finds some, asks=true lists every room's ask-for-it phrases",
    })))
}

fn t_goto(s: &mut Session, a: &Args) -> Result<Output> {
    if let Some(r) = get_str(a, "room") {
        if r == "hub" {
            let pid = s.sim.state.player.context("no player")?;
            s.sim.set_position(pid, glam::Vec3::new(0.0, 0.0, 6.0));
        } else if !s.sim.teleport_to_room(r) {
            bail!("unknown room '{r}' (or not a world scene; use `load scene=world`)");
        }
    } else if let Some(p) = vec_arg(a, "pos")?.filter(|v| v.len() == 3) {
        let pid = s.sim.state.player.context("no player")?;
        s.sim.state.world.interest.push(glam::Vec3::new(p[0], p[1], p[2]));
        s.sim.update_streaming(usize::MAX);
        s.sim.state.world.interest.pop();
        s.sim.set_position(pid, glam::Vec3::new(p[0], p[1], p[2]));
    } else {
        bail!("give room=<key> or pos=[x,y,z]");
    }
    s.step(2);
    Ok(Output::Json(player_json(s)))
}

fn t_room_reset(s: &mut Session, a: &Args) -> Result<Output> {
    let w = &s.sim.state.world;
    let id = match get_str(a, "key") {
        Some(k) => w.room(k).with_context(|| format!("no room '{k}'"))?.id,
        None => w.current_room.context("the player is not in a room")?,
    };
    s.sim.reset_room(id);
    Ok(Output::Json(json!({ "reset": id })))
}

fn t_room_check(_: &mut Session, a: &Args) -> Result<Output> {
    let path = get_str(a, "path").context("missing path")?;
    let text = std::fs::read_to_string(path)?;
    Ok(Output::Json(match pav_core::room::RoomDef::parse(&text) {
        // The file reads; each prop it places must also be in the library.
        Ok(d) => {
            let mut wrong: Vec<String> = d
                .objects
                .iter()
                .filter(|o| o.asset.is_some())
                .filter_map(|o| {
                    let error = o.placed().err()?;
                    Some(if error.contains(&o.called()) { error } else { format!("{}: {error}", o.called()) })
                })
                .collect();
            wrong.extend(pav_view::place::refused(&d));
            // A game's level: the game reads its own numbers and markers.
            let file = std::path::Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let said = pav_core::games::try_level(file, &text);
            let game = match &said {
                Some(Ok(())) => "built",
                Some(Err(_)) => "refused",
                None if d.game.is_empty() => "",
                None => "not checked: no game reads a file of this name as it starts",
            };
            let built = matches!(said, Some(Ok(())));
            wrong.extend(said.and_then(|s| s.err()).map(|e| format!("{e:#}")));
            if let Some(g) = pav_core::games::of_file(file) {
                wrong.extend(pav_core::games::check_models(g.key));
            }
            let mut out =
                json!({ "ok": wrong.is_empty(), "name": d.name, "size": d.layout.extent(), "objects": d.objects.len() });
            if !game.is_empty() {
                out["game"] = json!(game);
            }
            if d.player && built {
                let apart = crate::play_tools::apart(file, &text, &d);
                if !apart.is_empty() {
                    out["apart"] = json!(apart);
                    out["apart_means"] = json!(
                        "nobody can walk there from the start as the level begins: right behind a shut door or over a jump, else something is in the way (`play map=true` draws the floor, `side=true` the heights)"
                    );
                }
            }
            if !wrong.is_empty() {
                out["error"] = json!(wrong.join("; "));
            }
            out
        }
        Err(e) => json!({ "ok": false, "error": e }),
    }))
}

fn t_room_reload(s: &mut Session, _: &Args) -> Result<Output> {
    let dir = pav_core::room::rooms_dir();
    let (defs, errors) = pav_core::room::parse_all(&pav_core::room::load_sources(dir.as_deref()));
    let n = reload_rooms(&mut s.sim, defs);
    Ok(Output::Json(json!({ "dir": dir, "reloaded": n, "errors": errors })))
}

/// Applies freshly parsed room definitions: changed rooms are rebuilt, new/removed rooms
/// trigger a pavilion re-layout. Returns how many rooms changed.
pub fn reload_rooms(sim: &mut pav_core::Sim, defs: Vec<(String, pav_core::room::RoomDef)>) -> usize {
    if !sim.state.world.enabled {
        // Standalone room scene: rebuild it if it changed.
        let Some(slot) = sim.state.world.rooms.first().cloned() else { return 0 };
        if let Some((_, d)) = defs.into_iter().find(|(k, _)| *k == slot.key) {
            if serde_json::to_string(&d).ok() != serde_json::to_string(&*slot.def).ok() {
                let mut fresh = pav_core::Sim::empty(sim.state.seed);
                fresh.config = sim.config.clone();
                pav_core::scenes::build_standalone_room(&mut fresh, &slot.key, d);
                fresh.state.scene = sim.state.scene.clone();
                *sim = fresh;
                return 1;
            }
        }
        return 0;
    }
    let same_set = defs.len() == sim.state.world.rooms.len() && defs.iter().all(|(k, _)| sim.state.world.room(k).is_some());
    if !same_set {
        sim.rebuild_pavilion(defs);
        return 1;
    }
    let mut n = 0;
    for (k, d) in defs {
        let old = sim.state.world.room(&k).map(|r| r.def.clone());
        if let Some(old) = old {
            if serde_json::to_string(&d).ok() != serde_json::to_string(&*old).ok() {
                sim.replace_room(&k, d);
                n += 1;
            }
        }
    }
    n
}

fn t_stream(s: &mut Session, a: &Args) -> Result<Output> {
    if a.get("clear").and_then(|v| v.as_bool()).unwrap_or(false) {
        s.sim.state.world.interest.clear();
    }
    if let Some(p) = vec_arg(a, "point")?.filter(|v| v.len() == 3) {
        s.sim.state.world.interest.push(glam::Vec3::new(p[0], p[1], p[2]));
        s.sim.update_streaming(usize::MAX);
    }
    let st = &s.sim.state.statics;
    let fmt = |k: &pav_core::statics::RegionKey| format!("{k:?}");
    Ok(Output::Json(json!({
        "active": st.chunks.keys().map(fmt).collect::<Vec<_>>(),
        "dormant": st.dormant.keys().map(fmt).collect::<Vec<_>>(),
        "dormant_entities": s.sim.state.world.dormant_entities.values().map(|v| v.len()).sum::<usize>(),
        "interest": s.sim.state.world.interest.iter().map(|p| [p.x, p.y, p.z]).collect::<Vec<_>>(),
    })))
}

fn t_filmstrip(s: &mut Session, a: &Args) -> Result<Output> {
    let frames = get_u64(a, "frames", 8)?.clamp(1, 64) as usize;
    let every = get_u64(a, "every", 10)?.max(1);
    let cols = get_u64(a, "columns", 4)? as u32;
    let w = get_u64(a, "width", 320)? as u32;
    let h = get_u64(a, "height", 180)? as u32;
    let mv = vec_arg(a, "move")?.unwrap_or_default();
    let dir = glam::Vec2::new(mv.first().copied().unwrap_or(0.0), mv.get(1).copied().unwrap_or(0.0));
    let held = buttons_arg(a, "hold")?;
    let press = buttons_arg(a, "press")?;
    let mut shots = Vec::with_capacity(frames);
    for i in 0..frames {
        shots.push(s.render(w, h)?);
        if i + 1 < frames {
            for t in 0..every {
                let first = i == 0 && t == 0;
                let f = pav_core::InputFrame {
                    move_dir: dir.clamp_length_max(1.0),
                    held: held | if first { press } else { 0 },
                    pressed: if first { press } else { 0 },
                    ..Default::default()
                };
                s.sim.step(&f);
                s.sync_camera();
            }
            s.keep_events();
        }
    }
    let (tw, th, px) = pav_render::capture::tile_frames(&shots, w, h, cols);
    let png = pav_render::capture::encode_png(tw, th, &px)?;
    let path = PathBuf::from(get_str(a, "out").map(String::from).unwrap_or(format!("out/filmstrip-{}.png", s.sim.state.tick)));
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, &png)?;
    let meta = json!({ "path": path, "frames": frames, "every_ticks": every, "size": [tw, th], "tick": s.sim.state.tick });
    Ok(Output::Image { png, path: Some(path), meta })
}

fn t_audio_capture(s: &mut Session, a: &Args) -> Result<Output> {
    let (sound, music) = (get_str(a, "sound"), get_str(a, "music"));
    // The engine's and the running game's; failing that, the game's that has one of this name.
    let has = |b: &pav_audio::Bank| {
        sound.is_none_or(|n| n == "list" || b.sound(n).is_some()) && music.is_none_or(|n| n == "list" || b.music.contains_key(n))
    };
    let mut bank = pav_audio::Bank::of(s.sim.play().map(|p| p.key()));
    if !has(&bank)
        && let Some(theirs) = pav_core::games::GAMES.iter().map(|g| pav_audio::Bank::of(Some(g.key))).find(|b| has(b))
    {
        bank = theirs;
    }
    let bank = std::sync::Arc::new(bank);
    if sound == Some("list") || music == Some("list") {
        let sounds: Vec<&String> = bank.sounds.keys().collect();
        let music: Vec<&String> = bank.music.keys().collect();
        return Ok(Output::Json(json!({ "sounds": sounds, "music": music, "problems": bank.problems })));
    }
    if let Some(name) = sound
        && bank.sound(name).is_none()
    {
        bail!("no sound '{name}': sound=list shows them (sound/sounds.toml)");
    }
    if let Some(name) = music
        && !bank.music.contains_key(name)
    {
        let known: Vec<&str> = bank.music.keys().map(|k| k.as_str()).collect();
        bail!("no music '{name}' (sound/music.toml has {})", known.join(", "));
    }
    use pav_audio::Cue;
    let mut score = pav_audio::Score::new();
    let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
    // The music as it changes: from when, which track, how intense.
    let mut heard: Vec<(f32, Option<String>, f32)> = Vec::new();
    let mut seconds = get_f32(a, "seconds", if music.is_some() { 12.0 } else { 2.0 })?.clamp(0.1, 300.0);
    let fixed = a.contains_key("intensity").then(|| get_f32(a, "intensity", 0.0)).transpose()?;
    if let Some(name) = sound {
        // Three times, as they come: no two alike.
        match get_str(a, "say") {
            Some(text) => score.push((0.0, Cue::Speak(name.into(), text.into(), Default::default()))),
            None => score.extend((0..3).map(|k| (k as f32 * seconds / 3.0, Cue::Play(name.into(), Default::default())))),
        }
    } else if let Some(name) = music {
        let intensity = fixed.unwrap_or(0.0);
        score.extend([(0.0, Cue::Intensity(intensity)), (0.0, Cue::Music(Some(name.into())))]);
        heard.push((0.0, Some(name.into()), intensity));
    } else {
        let n = get_u64(a, "ticks", 180)?.max(1);
        let mv = vec_arg(a, "move")?.unwrap_or_default();
        let dir = glam::Vec2::new(mv.first().copied().unwrap_or(0.0), mv.get(1).copied().unwrap_or(0.0));
        let held = buttons_arg(a, "hold")?;
        let press = buttons_arg(a, "press")?;
        let aim = vec_arg(a, "aim")?.filter(|v| v.len() == 3).map(|v| glam::Vec3::new(v[0], v[1], v[2]));
        s.keep_events();
        let dt = s.sim.dt();
        let mut last = None;
        for i in 0..n {
            let f = pav_core::InputFrame {
                move_dir: dir.clamp_length_max(1.0),
                aim,
                held: held | if i == 0 { press } else { 0 },
                pressed: if i == 0 { press } else { 0 },
                ..Default::default()
            };
            s.sim.step(&f);
            s.sync_camera();
            let t = i as f32 * dt;
            // What the place sounds like, whenever it changes.
            let mut air = s.sim.ambience();
            air.intensity = fixed.unwrap_or(air.intensity);
            if last.as_ref() != Some(&air) {
                score.extend(Cue::air(&air).map(|c| (t, c)));
                if heard.last().is_none_or(|(_, m, k)| *m != air.music || (k - air.intensity).abs() > 0.2) {
                    heard.push((t, air.music.clone(), air.intensity));
                }
                last = Some(air);
            }
            // (Heard from where the camera looks, as in the game.)
            // (Of whom it follows now: the camera's own place is as of the last picture.)
            let ears = pav_audio::Listener { pos: s.sim.state.focus, right: s.camera.ground_axes().1 };
            for e in s.sim.drain_events() {
                let kind = serde_json::to_value(&e).ok().and_then(|v| v["type"].as_str().map(String::from)).unwrap_or_default();
                *kinds.entry(kind).or_default() += 1;
                score.extend(Cue::event(&e, &ears).map(|c| (t, c)));
            }
        }
        seconds = n as f32 * dt + 1.5;
    }
    let samples = pav_audio::render(bank, score, seconds, 44_100.0);
    let path = PathBuf::from(get_str(a, "out").map(String::from).unwrap_or(format!("out/audio-{}.wav", s.sim.state.tick)));
    pav_audio::write_wav(&path, &samples, 44_100)?;
    let h = pav_audio::listen::measure(&samples, 44_100.0);
    let mut out = json!({
        "path": path, "seconds": seconds,
        "heard": {
            "peak": round3(h.peak), "loudest_db": h.loudest_db.round(), "mean_db": h.mean_db.round(), "centre_hz": h.centre_hz.round(),
            "below_150_hz": round3(h.low), "above_4_khz": round3(h.high), "until_silent_s": round3(h.length), "stereo": round3(h.width),
        },
    });
    if heard.iter().any(|h| h.1.is_some()) {
        let one = |(t, m, k): &(f32, Option<String>, f32)| json!({ "from_s": round3(*t), "track": m, "intensity": round3(*k) });
        out["music"] = heard.iter().map(one).collect();
    }
    if !kinds.is_empty() {
        out["events"] = json!(kinds);
    }
    if let Some(p) = get_str(a, "picture") {
        let (w, h) = (900, 420);
        let rgb = pav_audio::listen::picture(&samples, 44_100.0, w, h);
        let rgba: Vec<u8> = rgb.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect();
        pav_render::capture::save_png(std::path::Path::new(p), w as u32, h as u32, &rgba)?;
        out["picture"] = json!(p);
    }
    Ok(Output::Json(out))
}

fn t_course(s: &mut Session, _: &Args) -> Result<Output> {
    let c = &s.sim.state.courses;
    Ok(Output::Json(json!({
        "run": c.hud(s.sim.state.tick, s.sim.dt()),
        "last": c.last,
        "best": c.best,
        "checkpoint": c.checkpoint.map(|(p, _)| [round3(p.x), round3(p.y), round3(p.z)]),
        "message": c.message.as_ref().map(|m| &m.0),
    })))
}

fn t_feel(s: &mut Session, _: &Args) -> Result<Output> {
    let f = s.sim.state.feel.report;
    let ms = s.sim.dt() * 1000.0;
    Ok(Output::Json(json!({
        "model": pav_core::params::ChoiceParam::name(s.sim.config.movement.model),
        "response_ticks": f.response_ticks,
        "response_ms": (f.response_ticks as f32 * ms).round(),
        "speed": round3(f.speed),
        "top_speed": round3(f.top_speed),
        "accel_ms": f.accel_ms.round(),
        "stop_ms": f.stop_ms.round(),
        "stop_dist": round3(f.stop_dist),
        "turn_ms": f.turn_ms.round(),
        "jump_height": round3(f.jump_height),
        "air_ms": f.air_ms.round(),
        "jump_dist": round3(f.jump_dist),
    })))
}

fn t_camera_bench(s: &mut Session, a: &Args) -> Result<Output> {
    use pav_view::CameraParams;
    let w = get_u64(a, "width", 320)? as u32;
    let h = get_u64(a, "height", 180)? as u32;
    let cols = get_u64(a, "columns", 4)? as u32;
    let base = s.camera.params.clone();
    let list: Vec<(String, CameraParams)> = match get_str(a, "presets") {
        None => CameraParams::PRESETS.iter().map(|(n, f)| (n.to_string(), f())).collect(),
        Some(spec) => spec
            .split(',')
            .map(|t| t.trim())
            .filter(|t| !t.is_empty())
            .map(|t| match t.parse::<f32>() {
                Ok(tilt) => Ok((format!("{tilt}°"), CameraParams { tilt, ..base.clone() })),
                Err(_) => CameraParams::PRESETS
                    .iter()
                    .find(|(n, _)| n.starts_with(t))
                    .map(|(n, f)| (n.to_string(), f()))
                    .ok_or_else(|| anyhow!("unknown preset '{t}'")),
            })
            .collect::<Result<_>>()?,
    };
    let mut shots = Vec::with_capacity(list.len());
    for (name, mut p) in list.iter().cloned() {
        if !name.starts_with("isometric") {
            p.yaw = base.yaw;
        }
        // (A game's own camera steps aside for them.)
        (s.camera.params, s.camera.own) = (p, None);
        shots.push(s.render(w, h)?);
    }
    s.camera.params = base;
    s.sync_camera();
    let (tw, th, px) = pav_render::capture::tile_frames(&shots, w, h, cols);
    let png = pav_render::capture::encode_png(tw, th, &px)?;
    let path = PathBuf::from(get_str(a, "out").map(String::from).unwrap_or(format!("out/camera-bench-{}.png", s.sim.state.tick)));
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, &png)?;
    let names: Vec<&str> = list.iter().map(|(n, _)| n.as_str()).collect();
    let meta = json!({ "path": path, "tiles": names, "size": [tw, th] });
    Ok(Output::Image { png, path: Some(path), meta })
}

fn t_npcs(s: &mut Session, a: &Args) -> Result<Output> {
    let prefix = get_str(a, "name").unwrap_or("");
    let player = s.sim.state.player;
    let r = |v: f32| (v * 1000.0).round() / 1000.0;
    let list: Vec<Value> = s
        .sim
        .state
        .entities
        .iter()
        .filter(|e| Some(e.id) != player && e.name.starts_with(prefix))
        .filter_map(|e| {
            let ch = e.character.as_ref()?;
            let feet = e.pos - glam::Vec3::Y * ch.height() * 0.5;
            let body = ch.puppet.as_ref().map(|d| d.body).unwrap_or(s.sim.config.puppet.body);
            Some(json!({
                "id": e.id.0,
                "name": e.name,
                "body": pav_core::params::ChoiceParam::name(body),
                "feet": [r(feet.x), r(feet.y), r(feet.z)],
                "vel": [r(ch.vel.x), r(ch.vel.y), r(ch.vel.z)],
                "facing_deg": r(ch.facing.to_degrees()),
                "grounded": ch.grounded,
                "ai": e.ai.as_ref().map(|a| serde_json::to_value(&a.def).unwrap_or_default()),
                "steps": ch.rig.as_ref().map(|r| r.steps),
                "flinch": r(ch.anim.hit_side.abs() + ch.anim.hit_fwd.abs()),
                // Guards: alert meter (1 = spotted) and whether they see the player this tick.
                "alert": e.ai.as_ref().filter(|a| matches!(a.def, pav_core::ai::AiDef::Guard { .. })).map(|a| r(a.alert)),
                "sees_player": e.ai.as_ref().filter(|a| matches!(a.def, pav_core::ai::AiDef::Guard { .. })).map(|a| a.sees),
            }))
        })
        .collect();
    Ok(Output::Json(json!(list)))
}

fn t_signal(s: &mut Session, a: &Args) -> Result<Output> {
    let name = get_str(a, "name").context("give name=<signal>")?.to_string();
    s.sim.state.signals.push(name.clone());
    s.step(1);
    Ok(Output::Json(json!({ "sent": name, "entities": s.sim.state.entities.len() })))
}
