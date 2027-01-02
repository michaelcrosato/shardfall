# Make a game on Pavilion

For an agent asked to build a game on this engine. Read this page whole; it is the
only one you need to start. Everything runs, renders and checks headless, and every tool is a CLI
command, a REPL line and an MCP tool.

## What you get
- **A simulation** at 60 ticks a second (`pav_core`): characters that walk, jump, climb and swim,
  rapier physics, pathfinding, shots, vehicles, zones, procedural animation. The same inputs
  and seed always play the same: snapshots, rewind and replays are exact.
- **A WebGPU renderer**, lighting to filters (cel, pixel, painterly...), set per level as data.
- **As data your game returns or ships:** its screen (HUD, buttons, menus, camera), models, sounds,
  music, saves, rounds and co-op on 52in1. Pad, keys, mouse and touch all work it. You never
  touch the app.
- **72 library props, 437 motion clips**, six kinds of body. **Three builds** from one source: Linux,
  Windows, and one self-contained HTML file.

## Work fast: what each answer costs
| After editing | See it with | Takes |
|---|---|---|
| the level, its `[game]` numbers, your models | `pav play scene=<key>`, `pav capture ..` | no build at all |
| the rules | `cargo build -p pav_tools --bin pav`, then the same | 6 seconds (in a fresh copy 1-2 minutes the first time; 45 s with `CARGO_INCREMENTAL=0`) |
| anything: does it still play? | `pav play scene=<key> bot=true seeds=20` | a second (seeds run side by side) |
| a number of the rules, several at once | the same with `vary="bow.cost=40,50,60; lives=8,12"` | a second or two, no build: `[game]` of the level as if it said so |
| a click, a button, a menu | `pav ui click=[x,y]`, `pav play take=..` | nothing (the same code as the window's) |
| the page | `scripts/build-web.sh --single-file --quick ..` | 10 seconds (the first time 1-2 minutes) |
| the page in a browser | `python3 -P scripts/page.py out/mygame.html ..` | 7 seconds, at full speed |
| why a jump falls short, where somebody got stuck | `pav play .. ticks=120 trace=4` (or `bot=true`) | no build: `[tick, x, y, z, on the ground]` |

(If the linker misses a symbol after a build that was cut short: `cargo clean -p pav_core`, and build again.)

So do everything with `pav`; build the page once it plays well, and check it once. Don't write your own
browser script, and don't read engine source to find a function: **`pav api find="spawn prop"`** gives
signatures with their documentation, `pav api name=SimEvent` one item whole.

## Start from one of two small games
- **`starter`**: somebody walks. Collect shards while slimes chase you.
- **`pairs`**: the player points and takes (a battle seen from above, a board, cards, towers). Nobody
  walks. Turn over stones two at a time.

Both are complete: rules, bot, screen, menu, level, a saved best. They are `crates/pav_core/src/games/
<key>.rs` with `<key>.toml` beside it. Read the one you start from (about 300 lines). Skip
`docs/HISTORY.md`, Shardfall's code and data (`arpg/`, `game/`) and `pavilion-lite/`; of `AGENTS.md`
only the "Key rules" apply to a game, and they are below.

```sh
cargo build -p pav_tools --bin pav                     # first build: a minute or two
alias pav=./target/debug/pav
pav play scene=pairs bot=true seeds=10                 # its bot wins 10/10
pav capture scene=starter ticks=120 width=640 height=360 out=out/a.png
printf 'load scene=starter\ninput move=[1,0] ticks=60\nplay\ncapture out=out/b.png\n' | pav repl
```
`START_HERE.md` has the Linux packages to install. With MCP (`.mcp.json`), the same tools are `mcp__shardfall__*`.

1. **Copy it**: `<key>.rs` and `<key>.toml` in the same folder. Rename the struct; set `const KEY` to
   your key (lowercase, no `/`); point `include_str!` at your files.
2. **Register it** in `games/mod.rs`: `pub mod <key>;` and a line in `GAMES`:
   `entry::<mykey::MyGame>("One sentence about it.", mykey::build)`. Now `scene=<key>` works in the
   tools, the window (`--scene <key>`) and the browser.
3. **Draw the level** in `<key>.toml`, your rules' numbers in its `[game]` table. `pav room_check
   path=<file>` has your game read it, and says what is wrong.
4. **Write the rules** in your `Game` impl (below).
5. **Teach the bot** every rule you add (`Game::bot`): it is how you, the tests and the next
   agent find out whether the game can be won.
6. **Copy the tests** from `crates/pav_core/tests/games.rs` to `tests/<key>.rs`: the bot wins on
   ten seeds (`games::sweep`), a careless player loses, and replays are exact.

## The level: a room file
`rooms/_template.toml` documents every field; search it.
- `[layout]`: an ASCII map per floor (`[[layout.layer]]`, 1 cell = 1 m; column = x east,
  row = z south) and a `legend` per character: floor and wall `blocks` (heights, colours,
  `destructible`, `crumble`), ladders, `prop`s, `label`s, `grass`, trigger `zone`s
  (`kill`, `water`, `checkpoint`, `conveyor`, `bounce`, `pad`, `camera`) and `marker = "<name>"`.
- **Markers** are your own pieces: `crate::scenes::markers(sim, "shard")` lists every
  marked cell (world positions, map order). `marker = "player"` is the start.
- `player = false`: nobody walks. The camera stands over the level's middle, or its `player` marker.
- `[[npc]]`: characters (`kind = biped | spider | lizard | beetle | blob | quadruped`, `look` colours and
  proportions, `ai = idle | wander | patrol | circle | follow | guard`); your game can drive them.
- `[[object]]`: props (`asset = "LIB/core/<name>"`: `pav assets find=barrel`; `"GAME/<key>/<name>"`: your
  own), physics objects, `[[joint]]`s and `[[chain]]`s.
- `[camera]` (`tilt`, `distance`, `yaw`, `ortho`), `[view]` (light, sky, fog, bloom, styles,
  filters: `pav params prefix=view` lists them), `[params]` (movement and physics while in
  the level: `pav params`). The player's hands are empty; `"bombs.weapon" = "bombs"` gives the
  engine's own.
- `[game]`: your rules' numbers, free-form; your `build` reads them (`def.game`).

To see a whole level from above: `camera preset=top`, `set path=camera.distance value=30`, `capture`.

## Your own models: `<key>.models.json`
`const MODELS: &'static str = include_str!("<key>.models.json")`: named parts (boxes, cylinders, cones,
spheres, tubes, extrusions, mirrored and repeated), centimetres, y up. They are `GAME/<key>/<name>` in the
level and for `sim.put("GAME/<key>/bow", at, yaw)?`, and part of every build.
```json
{ "bow": { "description": "A bow on a post.", "materials": { "wood": { "base": "MAT/oak_planks" } }, "mat": "wood",
  "parts": { "post": { "type": "cylinder", "radius": 8, "height": 120, "pos": [0, 60, 0] },
             "arm":  { "type": "box", "size": [90, 6, 6], "pos": [0, 120, 10], "color": "#c9a45a" } } } }
```
`pav asset_edit action=schema` lists every field, `action=check name=GAME/<key>/bow` finds mistakes,
`pav asset_preview name=GAME/<key>/bow views=true` draws it from four sides. What turns or moves by itself is a
model of its own: `sim.set_rotation(id, rot)`, `sim.set_position(id, at)`. Creatures: `sim.spawn_npc(name,
feet, facing, PuppetDef { skin: "#6cd66c".into(), ..PuppetDef::preset(BodyPlan::Blob) }, None, None)`.

## The hook: `pav_core::games::Game`
```rust
#[derive(Clone, Serialize, Deserialize)]
pub struct MyGame { /* the rules' state: score, timers, entity ids, outcome */ }

impl Game for MyGame {
    const KEY: &'static str = "mygame";
    fn pre(&mut self, sim: &mut Sim, input: &InputFrame, dt: f32, events: &mut Vec<SimEvent>)
        -> BTreeMap<EntityId, InputFrame>;          // before movement: inputs for characters you drive
    fn post(&mut self, sim: &mut Sim, dt: f32, events: &mut Vec<SimEvent>); // after physics: rules
    fn screen(&self, sim: &Sim) -> Screen;          // HUD, buttons, menu, camera (below)
    fn bot(&mut self, sim: &Sim) -> InputFrame;     // what a good player would do now
    fn outcome(&self) -> Outcome;                   // Playing | Won | Lost
    fn status(&self, sim: &Sim) -> serde_json::Value; // your state for tools and tests
    const MODELS, SOUNDS: &'static str;             // include_str! of your models and sounds
    fn ambience(&self, sim: &Sim, level: Ambience) -> Ambience; // the music now: raise `intensity` as it gets tense
    fn keep(&self) -> Option<Value>;                // what the player keeps between visits...
    fn restore(&mut self, kept: &Value);            // ...handed back when the game starts
    fn score(&self, sim: &Sim) -> Option<(f64, String)>; // for rounds on 52in1: higher is better
    fn prompts(&self, sim: &Sim) -> Vec<(&'static str, String)>; // ("move", "Collect the shards"): with the pad's or keys' glyphs
    const SEATS: u32 = 1;                           // more: several in one world (below)
}
pub fn build(sim: &mut Sim, rest: Option<&str>) -> Result<()>; // the scene; sets sim.state.play
```
Every method has a default. `build` gets the rest of a scene name `mygame/<rest>` (a level
number, say). Each tick runs: behaviours, your `pre`, characters move (your inputs replace
their own), physics, shots move and hit, your `post`. While `pre`/`post` run, your game is out
of `sim.state.play`: use `self` for your state and `sim` for the world. In `post`, `events`
already holds this tick's events: read them to react (`Hit { target, .. }` names the
character a shot struck: it is stunned, knocked back and safe from shots for 0.6 s), and push
your own. In a test, `sim.play()?.get::<MyGame>()` reads your game.

## The screen: HUD, buttons, menus, camera
Said anew each tick, in points of a screen 720 high, so a phone, a window and a TV show the same.
```rust
let mut s = Screen::default();
s.text(Anchor::TopLeft, 18.0, 14.0, 24.0, format!("Gold {}", self.gold)).title().color("#ffd25a");
s.bar(Anchor::BottomCenter, 0.0, -30.0, 260.0, 12.0, self.life);      // 0..1
s.label(boss + Vec3::Y * 2.0, 16.0, "The Warden");                   // over a point of the world
s.add(Place::World(at + Vec3::Y * 1.5), Draw::Bar { w: 46.0, h: 6.0, value: hp }).color("#e5534b");
s.arrow(self.goal);                                                   // a ring on it, or an arrow from the edge
s.ring(tower, 4.5).color("#ffffff88");                                // a circle on the ground, metres
// What can be taken, each with a number of yours:
s.button(1, Anchor::BottomCenter, 0.0, -40.0, 210.0, 54.0, "Next wave").about("+12 gold").key("jump");
for (i, at) in self.places.iter().enumerate() { s.spot(100 + i as u16, *at, 1.2); } // a place on the ground
if let Some(i) = self.chosen {                                        // beside a point of the world
    s.button_at(2, self.places[i], -85.0, -90.0, 160.0, 60.0, "Bow 50g").shut(self.gold < 50).first();
}
if self.over { s.menu("Held!", "Best: wave 9", ["Play again"]); }
s.camera = Some(Camera { fov: 70.0, ..Camera::new(eye, looked_at) }); // instead of the level's
```
- **Taken** comes in `pre`: `match input.raw.taken { 1 => self.send(), n @ 100.. => self.chosen = Some(n as usize -
  100), _ => {} }`, and a menu's row as `input.raw.choice` (1 the first). `raw.over` is what is pointed at.
  The engine draws buttons and their `key`'s glyph (an action, or a key: `"1"`, `"q"`), finds clicks and taps,
  keeps them on the screen and clear of a touch screen's pause button; with a pad the stick goes from one to the
  next and Cross takes (it starts at `first()`, or nearest the middle). `shut` ones can't be taken. A bot takes
  one alike: `input.raw.taken = 2`.
- A click on nothing in particular: `input.just(buttons::PRIMARY)`, with `input.aim` the point of the ground.
- `sim.pop(at, "+2", "#ffd25a")`: a word that floats up and fades. `sim.say("Wave 3")`: centre top for a while.
- **First person:** keep `yaw` and `pitch`, turn them in `pre` (`self.yaw += input.raw.look.x; self.pitch =
  (self.pitch + input.raw.look.y).clamp(-1.4, 1.4)`), and in `screen`:
  ```rust
  s.mouse_look = true;                                        // the mouse, the right stick, or a finger on the right half
  s.camera = Some(Camera::look(eye, self.yaw, self.pitch));   // eye: sim.feet(player) + Vec3::Y * 1.6
  s.hold("LIB/core/sword", Vec3::new(0.3, -0.25, 0.6), Vec3::new(-8.0, 20.0 + 60.0 * self.swing, 10.0)); // in view
  ```
  One's own body isn't seen, only its shadow. A shot: `sim.raycast(c.eye, c.ahead(), 60.0, None)`.
- **Over the shoulder:** the same yaw and pitch, `s.camera = Some(sim.over_shoulder(player, yaw, pitch, 2.6, 0.6))`.
- `s.own_menu = true` hands you Esc and Options as `raw.menu`. `input.raw` also has the sticks and triggers as
  pushed. `move_dir` is already turned by your camera.
- **Start again, next level:** `sim.play_scene(None)` or `sim.play_scene(Some("2"))` in `pre` or
  `post` builds `<key>` or `<key>/2` at the end of the tick; what `keep` returns goes with it.
- **Another place beside the level** (a cellar, a shop): `sim.add_set("cellar", def)` in `build`, then
  `sim.enter_set("cellar", "door")`: everybody goes to that marker, under its own camera, light and
  sound; the place left keeps its state, and whoever you spawned there stays behind in it (`play set=cellar`
  looks at it).
- Nothing of the engine's is over it but the pause menu (Esc). Where somebody walks, a touch screen has a
  stick and the buttons your `prompts` name, or `s.touch = vec![("bomb".into(), "Fire".into())]`.

## Building blocks
| You need | Use (`pav api name=..` for the whole of one) |
|---|---|
| The player | `sim.state.player` walks by the keys' `InputFrame` (`move_dir`; `held` and `pressed` bits: `buttons::JUMP`...); `sim.feet(id)` is where a character stands (`pos` is its centre) |
| Characters you drive | return inputs from `pre`: `out.insert(id, InputFrame::toward(feet, point, 0.5))` walks one there at half speed; along a road, its next corner |
| Pickups, scenery | `sim.put(asset, at, yaw)`, or a plain shape: `sim.spawn(Spawn::new("gem", pos).visual(Visual::new(shape, Color::hex("#7fe3ff"))).behavior(Behavior::Spin { speed }))`; `sim.despawn(id)` |
| Something carried | `sim.carry(who, item, Vec3::new(0.0, 0.9, 0.45))` (to their right, up, ahead of their feet): it goes where they go, into another place as well; `sim.let_go(item)` puts it down before them, `sim.carrier(item)` says who |
| Moving platforms, emitters | `Behavior::Move`, `Rotate`, `Emitter`, `Spawner`, or `[[object]]` in the level |
| Vehicles | `vehicle = { kind = "car" }` (`"boat"`, `"helicopter"`) on an `[[object]]`, or `sim.spawn_vehicle(..)`. E gets in and out, `sim.enter_vehicle(who, id)` seats them. A bot holds `sim.stick_to(id, point)`; `sim.drive_to(id, point, pace)` is a rival's driver |
| Shots | `sim.state.projectiles.spawn(Projectile { pos, vel, radius, life, color, knockback, gravity, owner, team, damage })`, stopped by walls; `Team::Enemy` shots hit characters (a `Hit` event; with `knockback: 0.0` nobody is thrown or stunned and every shot counts), `Team::Player` shots things with `health` |
| Running and jumping | the level's `[params]`: `"movement.speed"` (6 m/s), `"movement.jump_height"` (1.35 m), `"movement.gravity"` (32: more of it is a shorter, heavier jump of the same height), `"movement.air_control"` (0.55), `coyote_time`, `jump_buffer`, `jump_cut`. No build; `pav params prefix=movement` has them all |
| Seen from the side | in `screen`: `s.camera = Some(Camera::new(at + Vec3::new(0.0, 2.0, 12.0), at))`, `at` being who it follows; `play side=true` draws the level's heights as text, `play trace=4` tells where a jump went |
| Pathfinding | `nav::NavGrid::for_room(sim)` (the level's walkable grid); `grid.path(from, to)`; `grid.flow(goal, reach)` steers many chasers at once |
| Effects | push `SimEvent`s: `Coin`, `Pickup`, `Hit`, `Explosion`, `Shot`, `Land`...: seen and heard. In a colour and size of yours, silent: `SimEvent::burst(pos, "#ffcc66", 0.8)`. A thing for a moment: `Spawn::new(..).visual(..).lasting(0.3)` |
| Sounds | `events.push(SimEvent::sound("name", pos))`, of `sound/sounds.toml` or your `SOUNDS` (`[sound.NAME]`, the same format). `audio_capture sound=NAME picture=out/s.png` shows it |
| Voices | `events.push(SimEvent::speak("voice.woman", "Who goes there?", pos))`: a murmur with the line's rhythm and melody, in any language (`man`, `woman`, `child`, `old`, `ogre`, `imp`, or a sound of yours with `wave = "voice"`); show the words with `s.label`. Cries and grunts: a sound whose layer has `say = "rau", growl = 0.8` |
| Music | the level's `[sound] music = "depths"` (`sound/music.toml`), or your own `[music.NAME]` in `SOUNDS`: bars of notes, parts that come in by `intensity` |
| Colours | `Color::hex("#7fe3ff")`, `Color::mix(a, b, 0.5)` gives hex for a screen or a look |
| Looks | the level's `[view]`; `pav look` lists looks and filters |
| Animation | characters animate by themselves. One of 437 motion clips (`pav assets kind=clip find=wave`): `sim.play_clip(id, "SET/Clip", Motion::Once)`, `Gesture` (arms only, it walks on), `Loop`, `Hold` (stays down); it says how long it takes. In the level: `clips = ["SET/Clip"]` on an `[[npc]]` |

## Several players in one world
`const SEATS: u32 = 4`, and your rules go over `sim.players()` (each one's `seat`, character `id` and
`input` this tick) instead of `sim.state.player`. `screen`, `score` and `bot` are about
`sim.me()`, the player whose screen it is. Friends on 52in1 then play in one world over any network,
each one's own character answering at once, and more controllers join on one screen: one picture with
everybody in it, or with `s.split = true` in `screen` one each, with the camera and HUD you say for them (two side
by side, four in quarters; the starter: `split = true` in its level). Where the player points (`spot`, `button`), each goes
about with their own pad, and what they take comes in their own `input.raw.taken` (`pairs`).
`join` and `leave` have defaults; `games::players::seat_color(seat)` colours your HUD;
`sim.state.players.versus`: they play against each other (`score` ranks them).
`play players=3 bot=true seeds=10` plays it headless; `input seat=1 move=[1,0]` and `play take=12 seat=1` are the second
player's. Both templates seat four.

## Controls: controller first, the same game on every device
Design for a controller on a TV; keyboard and mouse play the same game, touch is an add-on.
- **Play** reads `InputFrame` bits: `buttons::JUMP` is Cross / Space, `USE` Square or R2 / F (a click is
  `PRIMARY`: to shoot, take either), `CROUCH` Circle / C, `CRAWL` Triangle / Z, `INTERACT` D-pad right / E, `FOCUS` L2 / Shift;
  `move_dir` is the left stick / WASD, `aim` the right stick / mouse. As words (`key`, `prompts`): `jump`, `bomb`,
  `crouch`, `crawl`, `interact`, `move`, `aim`.
- **Prompts** follow the device used last, drawn, never typed. PS, and Create + Options together, are 52in1's.
- **Touch:** automate what is low skill there (attack the nearest foe) without changing play on a pad.

## Rules that keep it working
- **Same inputs and seed, same game.** Random numbers come from `sim.state.rng` (`range`, `below`,
  `f32`); never read the clock; never let `HashMap`/`HashSet` iteration order reach game state (`BTreeMap`, or sort).
- **All game state lives in your struct or in entities**, and your struct is `Clone` + serde. A cache that
  follows from the level (a nav grid) is `#[serde(skip)]` and rebuilt when missing.
- **`pav_core` has no window, GPU or audio code**, and game code must run in the browser: no
  threads, blocking calls or file access (embed data with `include_str!`).

## Check your work (no screen needed)
| Question | Command (`pav <tool>` or a `pav repl` line) |
|---|---|
| Can it be won? Lost? | `play bot=true seeds=20` (wins, seconds, the state of every run not won; each gets 60 s: `ticks=7200` is 120) |
| What happened, and when? | `pav play scene=<key> seed=7 bot=true log=true`: a run in a page of text, each change of your `status`, sound and word with its second (put health, ammo, foes and doors in `status`) |
| What's on screen? | `play` says it as text (`said`: what `sim.say` has up); `ui width=1280 height=720 device=pad image=true out=out/a.png` draws it as on that device (`mouse`, `pad`, `touch`); to watch the bot, repeat `play bot=true ticks=30` and `capture` |
| Where can one walk? | `play map=true`: the walkable floor (what `NavGrid::for_room` sees), a letter a metre, with who stands where |
| Does a rule fire? | `input move=[1,0] ticks=30`, `play take=101,Bow`, `play choose=1`, then `play` |
| What does it look like from there? | `camera eye=[0,3,12] at=[0,1,0] fov=70`, then `capture` (`camera preset=default` goes back); `filmstrip` for motion in one image |
| What does it sound like? | `audio_capture ticks=300` (as played) or `sound=NAME` / `music=NAME`, with `picture=out/s.png` |
| What went wrong quietly? | `warnings` in any answer. A panic says where it was, and the session stands at the tick before it |
| Same every time? | `record_save path=out/r.json` (`matches`: it plays it again at once); `rewind`, `snapshot_save`/`snapshot_load` |
| Is it fast? | `pav bench scene=<key> ticks=1200` |
| Does it still pass? | `cargo test -p pav_core --test <key>`, `cargo clippy -p pav_core --all-targets -- -D warnings`, `cargo fmt --all` |
| The page, once | `python3 -P scripts/page.py out/mygame.html wait=2 read say="Next wave" bot=200 shot bot=600 read shot fps`, and with `--phone tap=420,200`: clicks, taps, keys, pad, the words on the screen, pictures, frames a second, errors; `bot=S` has your bot play S seconds of it in a moment (a later wave, the end) |

## Ship it
- **Browser, one file:** `scripts/build-web.sh --single-file --scene <key> --title "My Game"
  --out out/mygame.html`: 8 MB to send, runs from `file://` in Chrome or Edge (a few minutes; `--quick`
  while testing: twice the size).
- **Window:** `cargo run -p pav_app -- --scene <key>` (`xvfb-run -a` without a display). **Windows `.exe`:**
  `scripts/build-windows.sh` (after `scripts/setup-linux.sh`).
- **On 52in1:** copy `crates/pav_core/src/games/starter.hub.json`, change every line, and add `--hub FILE --model
  "THE MODEL THAT WROTE IT" --effort LEVEL`. With a `score()` your game plays rounds side by side
  (`parallel`) and, where somebody walks, against the others' ghosts (`ghost`) with nothing else to write, and with `SEATS`
  in one world (`shared-world co-op 2-4`, `versus`, `same-screen co-op 2-4`, with `s.split` `split-screen`);
  `scripts/hub-check.sh out/mygame.html` plays them in the hub's own harness. Covers:
  `page.py out/mygame.html --size 640x480 wait=2 shot=title.jpg`, then two of play. Putting it there is your
  person's to say: they do it at https://52in1.com/upload, or you with a key of theirs
  (https://52in1.com/lib/hub/publish.md: one call checks it, the same call publishes).

## Limits today
- Drawing from game state without an entity (`pav_view::assets::emit_asset`) is code outside `pav_core`.

## Report back
When you hand the game back, add a short **engine feedback** section for an engine agent who has
never seen your work: what you used, the engine source you had to read and why, what you wrote that
the engine should have had (with the file), wrong or missing docs, and the one change that would have
helped most.
