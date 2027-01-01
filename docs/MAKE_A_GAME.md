# Make a game on Pavilion

For an agent asked to build a game on this engine. Read this page whole; it is the
only one you need to start. Everything runs, renders and checks headless, and every tool is a CLI
command, a REPL line and an MCP tool.

## What you get
- **A simulation** at 60 ticks a second (`pav_core`): characters that walk, jump, climb and swim,
  rapier physics, pathfinding, shots, zones, procedural animation, library props. The same inputs
  and seed always play the same: snapshots, rewind and replays are exact.
- **A WebGPU renderer**, lighting to filters (cel, pixel, painterly...), set per level as data.
- **Sound and music as text** (`sound/*.toml`), and your own screen: HUD, menus, camera, saves and
  rounds on 52in1 are data your game returns. You never touch the app.
- **Tools** (`pav`): capture a frame, step time, drive the player, run your bot over many seeds,
  hear a sound as a picture. Images come back as PNGs you can look at.
- **Three builds** from one source: Linux, Windows, and one self-contained HTML file.

Start from the **starter game**. Shardfall (`arpg/`) and the pavilion's rooms are examples, not
starting points.

## Read this, skip that
- **Use:** this page; `crates/pav_core/src/games/` (the hook and the starter, about 600
  lines); `rooms/_template.toml` (the level format: search it for a field); `docs/REFERENCE.md`
  "Tools" (search for a tool); `pav help`.
- **`AGENTS.md`**: its "Key rules" apply to your game (below), its workflow (journal, pull requests,
  escalations) doesn't: follow your own task's instructions for commits and delivery.
- **Skip:** `docs/HISTORY.md`, the asset-store plans, Shardfall's code and data (`arpg/`, `game/`),
  `pavilion-lite/`.

## Quick start
```sh
cargo build -p pav_tools --bin pav                     # first build: a few minutes
alias pav=./target/debug/pav
pav play scene=starter bot=true seeds=10               # the starter's bot wins 10/10
pav capture scene=starter ticks=120 width=640 height=360 out=out/starter.png
printf 'load scene=starter\ninput move=[1,0] ticks=60\nplay\ncapture out=out/a.png\n' | pav repl
cargo test -p pav_core --test games                    # the starter's tests
cargo run -p pav_app -- --scene starter                # the window (WASD; needs a display)
```
`START_HERE.md` has the Linux packages to install. With MCP (`.mcp.json`), the same tools are `mcp__shardfall__*`.

**The edit loop.** `pav` reads your level file at every `load`, so the map and its `[game]` numbers
need no rebuild. After a change to your rules, `cargo build -p pav_tools --bin pav` takes seconds.

## Your game in six steps
1. **Copy the starter.** `crates/pav_core/src/games/starter.rs` and `starter.toml` to
   `<key>.rs` and `<key>.toml` in the same folder. Rename the struct; set `const KEY` to your
   key (lowercase, no `/`); point `include_str!` at your level.
2. **Register it.** In `games/mod.rs`: `pub mod <key>;` and one line in `GAMES`:
   `entry::<mykey::MyGame>("One sentence about it.", mykey::build)`. Now `load scene=<key>`
   works in the tools, the window (`--scene <key>`) and the browser (`?scene=<key>`).
3. **Draw the level** in `<key>.toml` (next section), with your rules' numbers in its `[game]`
   table (the starter's `Rules`). `pav room_check path=<file>` checks it.
4. **Write the rules** in your `Game` impl (the hook, below).
5. **Teach the bot** every rule you add (`Game::bot`): it is how you, the tests and the next
   agent find out whether the game can be won.
6. **Copy the tests** in `crates/pav_core/tests/games.rs` to `tests/<key>.rs`: the bot wins on
   ten seeds, a careless player loses, and snapshots, rewind and replays are exact.

## The level: a room file
A level is a room file (`rooms/_template.toml` documents every field; the pavilion's
`rooms/*.toml` are working examples):
- `[layout]`: an ASCII map per floor (`[[layout.layer]]`, 1 cell = 1 m; column = x east,
  row = z south) and a `legend` per character: floor and wall `blocks` (heights, colours,
  `destructible`, `crumble`, `ghost`), ladders, `prop`s, `label`s, `grass`, trigger `zone`s
  (`kill`, `water`, `checkpoint`, `conveyor`, `bounce`, `pad`, `camera`, course
  `start`/`gate`/`finish`) and `marker = "<name>"`.
- **Markers** are your own pieces: `crate::scenes::markers(sim, "shard")` lists every
  marked cell (world positions, map order). `marker = "player"` is the start.
- `[[npc]]`: characters (`kind = biped | spider | lizard | beetle | blob | quadruped`, `look` colours and
  proportions, `ai = idle | wander | patrol | circle | follow | guard`). Your game can drive
  them instead (the starter's slimes).
- `[[object]]`: library props (`asset = "LIB/core/<name>"`; `pav assets find=barrel` searches,
  `assets shelf=prop` lists the best), physics objects, `[[joint]]`s and `[[chain]]`s.
- `[camera]` (`tilt`, `distance`, `yaw`, `ortho`), `[view]` (light, sky, fog, bloom, styles,
  filters: `pav params prefix=view` lists them), `[params]` (movement and physics while in
  the level: `pav params`).
- `[game]`: your rules' numbers, free-form; your `build` reads them (`def.game`).
- `entrance` is required by the format; with a `player` marker a level doesn't use it.

Read the level with `games::level_text(KEY, include_str!(...))`: the file on disk when running
from the repository, else the copy built in (tests, the browser, an executable). To see a whole
level from above: `camera preset=top`, `set path=camera.distance value=30`, `capture`.

## The hook: `pav_core::games::Game`
```rust
#[derive(Clone, Serialize, Deserialize)]
pub struct MyGame { /* the rules' state: score, timers, entity ids, outcome */ }

impl Game for MyGame {
    const KEY: &'static str = "mygame";
    fn pre(&mut self, sim: &mut Sim, input: &InputFrame, dt: f32, events: &mut Vec<SimEvent>)
        -> BTreeMap<EntityId, InputFrame>;          // before movement: inputs for characters you drive
    fn post(&mut self, sim: &mut Sim, dt: f32, events: &mut Vec<SimEvent>); // after physics: rules
    fn screen(&self, sim: &Sim) -> Screen;          // your HUD, menu, camera, mouse look (below)
    const SOUNDS: &'static str = include_str!("mygame.sounds.toml"); // your sounds and music
    fn ambience(&self, sim: &Sim, level: Ambience) -> Ambience; // the music now: raise `intensity` as it gets tense
    fn keep(&self) -> Option<Value>;                // what the player keeps between visits...
    fn restore(&mut self, kept: &Value);            // ...handed back when the game starts
    fn score(&self, sim: &Sim) -> Option<(f64, String)>; // for rounds on 52in1: higher is better
    const SEATS: u32 = 1;                           // more: several in one world (below)
    fn hud(&self, sim: &Sim) -> Vec<String>;        // quick text lines, top left
    fn prompts(&self, sim: &Sim) -> Vec<(&'static str, String)>; // ("move", "Collect the shards"): drawn as the pad's or keys' glyphs
    fn status(&self, sim: &Sim) -> serde_json::Value; // your state for tools and tests
    fn outcome(&self) -> Outcome;                   // Playing | Won | Lost
    fn bot(&mut self, sim: &Sim) -> InputFrame;     // what a good player would press now
}
pub fn build(sim: &mut Sim, rest: Option<&str>) -> Result<()>; // the scene; sets sim.state.play
```
Every method has a default. `build` gets the rest of a scene name `mygame/<rest>` (a level
number, say). Each tick runs: behaviours, your `pre`, characters move (your inputs replace
their own), physics, shots move and hit, your `post`. While `pre`/`post` run, your game is out
of `sim.state.play`: use `self` for your state and `sim` for the world. In `post`, `events`
already holds this tick's events: read them to react (`Hit { target, .. }` names the
character a shot struck: it is stunned, knocked back and safe from shots for 0.6 s), and push
your own. From outside, `sim.play()?.get::<MyGame>()` reads your game; in a test,
`sim.state.play.as_mut().unwrap().get_mut::<MyGame>().unwrap()` changes it.

## The screen: HUD, menus, camera
`screen()` returns a `Screen` (`games/screen.rs` documents every field), said anew each tick.
Places and sizes are points of a screen 720 high, so a phone, a window and a TV show the same.
```rust
let mut s = Screen::default();
s.text(Anchor::TopLeft, 18.0, 14.0, 24.0, format!("Score {}", self.score)).title().color("#ffd25a");
s.bar(Anchor::BottomCenter, 0.0, -30.0, 260.0, 12.0, self.life);      // 0..1
s.arrow(self.goal);                                                   // a ring on it, or an arrow from the edge
s.label(boss_pos + Vec3::Y * 2.0, 16.0, "The Warden");               // over a point of the world
s.add(Place::Screen(Anchor::TopRight, -40.0, 40.0), Draw::Circle { r: 9.0 }).color("#ff6b6b");
if self.over { s.menu("Caught!", "Best: 12.4 s", ["Try again"]); }    // pad, keys, mouse and touch move through it
s.camera = Some(Camera { fov: 70.0, ..Camera::new(eye, looked_at) }); // instead of the one that follows
s.mouse_look = true;                                                  // first person: the mouse turns `raw.look`
```
- A menu's row comes back in `pre` as `input.raw.choice` (1 the first; `raw.turn` -1/1 for a
  row with a `value`). `s.own_menu = true` hands you Esc and Options as `raw.menu`.
- `input.raw` also has the sticks as pushed, the triggers (0..1), `look` (radians turned this
  tick, by mouse or right stick) and the pointer. `move_dir` is already turned by your camera.
- **Start again, next level:** `sim.play_scene(None)` or `sim.play_scene(Some("2"))` in `pre` or
  `post` builds `<key>` or `<key>/2` at the end of the tick; what `keep` returns goes with it.
- **Another place beside the level** (a cellar, a shop, a story's scene): `sim.add_set("cellar", def)`
  (a `RoomDef` of its own file) in `build`, then `sim.enter_set("cellar", "door")` in your rules: everybody
  goes to that marker, under its own camera, light, sound and `[params]`. Only the place you are in
  (`sim.set()`) is simulated and drawn; the others keep their state. `play set=cellar` looks at it.
- `play` prints the screen as text and `play choose=1` takes a row; `ui click=[x,y]` clicks one.
- Nothing of the engine's is over it but the pause menu (Esc). A touch screen has a stick and the
  buttons your `prompts` name, or `s.touch = vec![("bomb".into(), "Fire".into())]`.

## Several players in one world
`const SEATS: u32 = 4`, and your rules go over `sim.players()` (each one's `seat`, character `id` and
`input` this tick) instead of `sim.state.player`. `screen`, `hud`, `score` and `bot` are about
`sim.me()`, the player whose screen it is. Friends on 52in1 then play in one world over any network,
each one's own character answering at once, and more controllers join on one screen.
- `join` and `leave` have defaults (a character beside the start, in the seat's colour).
  `games::players::seat_color(seat)` colours your HUD.
- `sim.state.players.versus`: they play against each other (`score` ranks them), not together
  (`outcome` is everyone's). Players walk through each other unless `movement.players_pass` is off.
- `play players=3 bot=true seeds=10` plays it headless, each by your bot. The starter seats four.

## Building blocks
| You need | Use |
|---|---|
| The player | `sim.state.player`; it walks by the keys' `InputFrame` (`move_dir`; `held` and `pressed` bits: `buttons::JUMP`...); `sim.feet(id)` is where a character stands (`pos` is its centre) |
| Characters | `[[npc]]` in the level, or `sim.spawn_npc(name, feet, facing, PuppetDef::preset(BodyPlan::Blob), None, None)`; drive them from `pre` |
| Pickups, hazards, scenery | `sim.spawn(Spawn::new("name", pos).visual(Visual::new(shape, Color::hex("#7fe3ff"))).behavior(Behavior::Spin { speed }))`; `sim.despawn(id)`; `sim.set_position(id, feet)` |
| Moving platforms, emitters, spinners | `Behavior::Move`, `Rotate`, `Emitter`, `Spawner` (`entity.rs`), or `[[object]]` in the level |
| Vehicles | `vehicle = { kind = "car" }` (`"boat"`, `"helicopter"`; `seats`, `route`: `rooms/harbour.toml`) on an `[[object]]`, or `sim.spawn_vehicle("boat", VehicleDef::preset(VehicleKind::Boat), feet, rot, None)`. E gets in and out (clear it from the input `pre` returns to keep them in), `sim.enter_vehicle(who, id)` seats them. Your `bot` holds `sim.stick_to(id, point)`; `sim.drive(id, Controls { .. })` is your own steering, `sim.drive_to(id, point, pace)` a rival's |
| Shots | `sim.state.projectiles.spawn(Projectile { pos, vel, radius, life, color, knockback, gravity, owner, team, damage })`: plain structs, stopped by walls; `Team::Enemy` shots hit characters (a `Hit` event), `Team::Player` shots hit things with `health` |
| Pathfinding | `nav::NavGrid::for_room(sim)` (the level's walkable grid, up and down steps and ramps too; `build_from` for another storey); `grid.path(from, to)` (None: no way; `path_near` goes as far as one can); `grid.flow(goal, reach)` steers many chasers at once; `grid.walkable(p)` |
| Messages | `sim.say("text")`: centre top for a few seconds |
| Effects | push `SimEvent`s from `pre`/`post`: `Coin`, `Pickup`, `Hit`, `Explosion`, `Shot`, `Jump`, `Land`...: they are seen and heard |
| Sounds | `events.push(SimEvent::sound("name", pos))` plays one of `sound/sounds.toml` or of your `SOUNDS` (`[sound.NAME]`, the same format). `audio_capture sound=NAME picture=out/s.png` shows it |
| Music | the level's `[sound] music = "depths"` (`sound/music.toml`), or your own `[music.NAME]` in `SOUNDS`: bars of notes, parts that come in by `intensity` (`Game::ambience`) |
| Tuning | your numbers: the level's `[game]`; the engine's: `pav params`, `pav set path=movement.speed value=4.5` (movement, physics, camera, view), and a level's `[params]` set them while in it |
| Looks | the level's `[view]`; `pav look` lists looks and filters; `rooms/mix_match.toml` mixes styles per part |
| Animation | characters animate procedurally; motion clips: `pav assets shelf=clip`, then `clips = ["SET/Clip"]` on an `[[npc]]` |

## Controls: controller first, the same game on every device
Design for a controller on a TV; keyboard and mouse play the same game, touch is an add-on.
`pav_ui::controls` is the one table:
- **Play** reads `InputFrame` bits: `buttons::JUMP` is Cross / Space, `USE` Square / F, `CROUCH`
  Circle / C, `CRAWL` Triangle / Z, `INTERACT` D-pad right / E, `FOCUS` L2 / Shift; `move_dir` is
  the left stick / WASD, `aim` the right stick / mouse.
- **Prompts** follow the device used last, drawn, never typed: return them from `prompts`, or put
  `Draw::Button` on your screen.
- **Menus:** the D-pad moves, Cross takes, Circle goes back, Options pauses. Big and sparse: one
  thing to a row. PS, and Create + Options together, are 52in1's: never use them.
- **Touch:** automate what is low skill there (attack the nearest foe) without changing play on a pad.

## Rules that keep it working
- **Same inputs and seed, same game.** Random numbers come from `sim.state.rng` (`range`, `below`,
  `f32`); never read the clock; never let `HashMap`/`HashSet` iteration order reach game state (`BTreeMap`, or sort).
- **All game state lives in your struct or in entities**, and your struct is `Clone` + serde
  (snapshots are clones; files and the replay hash are its CBOR). A cache that follows from
  the level (a nav grid) is `#[serde(skip)]` and rebuilt when missing.
- **`pav_core` has no window, GPU or audio code**, and game code must run in the browser: no
  threads, blocking calls or file access (embed data with `include_str!`).
- **Check with the tools, not by reading engine code.** If a tool or error message didn't tell
  you what you needed, that is engine feedback.

## Check your work (no screen needed)
| Question | Command (`pav <tool>` or a `pav repl` line) |
|---|---|
| Can it be won? Lost? | `play bot=true seeds=10` (wins, seconds, the state of every run not won; each gets 60 s: `ticks=7200` is 120) |
| What's on screen? | `capture width=640 height=360 out=out/a.png`; `filmstrip` for motion in one image; to watch the bot, repeat `play bot=true ticks=30` and `capture` in a `pav repl` |
| Does a rule fire? | `input move=[1,0] ticks=30`, then `play` (screen, outcome, `status`) |
| What does it look like from there? | `camera eye=[0,3,12] at=[0,1,0] fov=70`, then `capture` (`camera preset=default` goes back) |
| What does it sound like? | `audio_capture ticks=300` (as played) or `sound=NAME` / `music=NAME`, with `picture=out/s.png`: a spectrogram, loudness and tone |
| What went wrong quietly? | `warnings` in any answer: a missing asset, a mistake in a file |
| Where is everything? | `entities`, `player`, `status` (with the state hash) |
| Same every time? | `record_save path=out/r.json` (`matches`: it plays it again at once), `replay path=out/r.json`; `rewind`, `snapshot_save`/`snapshot_load` |
| Is the level valid? | `room_check path=crates/pav_core/src/games/<key>.toml` |
| Does it run fast? | `bench scene=<key> ticks=1200` |
| Does it still pass? | `cargo test -p pav_core --test <key>`, `cargo clippy -p pav_core --all-targets -- -D warnings`, `cargo fmt --all` |

## Ship it
- **Window:** `cargo run -p pav_app -- --scene <key>` (`xvfb-run -a` without a display); F5 restarts.
- **Windows `.exe`:** `scripts/build-windows.sh` (after `scripts/setup-linux.sh`).
- **Browser, one file:** `scripts/build-web.sh --single-file --scene <key> --title "My Game"
  --out out/mygame.html` (`--quick` while testing): 10 MB, runs from `file://` in Chrome or Edge.
- **On 52in1:** copy `crates/pav_core/src/games/starter.hub.json`, change every line, and add `--hub FILE --model
  "THE MODEL THAT WROTE IT" --effort LEVEL`. With a `score()` your game plays rounds side by side
  (`parallel`) and against the others' ghosts (`ghost`) with nothing else to write, and with `SEATS`
  in one world (`shared-world co-op 2-4`, `versus`, `same-screen co-op 2-4`);
  `scripts/hub-check.sh out/mygame.html` plays them in the hub's own harness.

## Limits today
- Several players on one screen share its camera (no split screen).
- Drawing from game state without an entity (`pav_view::assets::emit_asset`) is code outside `pav_core`.

## Report back
When you hand the game back, add a short **engine feedback** section for an engine agent who has
never seen your work: what you used, the engine source you had to read and why, what you wrote that
the engine should have had (with the file), wrong or missing docs, and the one change that would have
helped most.
