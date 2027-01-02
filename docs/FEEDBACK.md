# Test-game feedback

Engine feedback from test games: a fresh agent builds a vertical slice of a 1985-2015 classic on
this engine, then evaluates the engine. Each game is stored as one self-contained HTML file in
`michaelcrosato/ai-hub` (`games/`, source zip in `sources/`). The maintainer checks each claim
against the code, fixes what blocks the next game, and waits for patterns before larger work:
features everyone uses, features no one uses, problems that keep coming back. Newest game first
under "Games"; the tally is updated with every game.

**Prompt.** The user's template, with the game's name, year and platforms as SOURCE: build an
original spiritual successor as one complete, polished level that doubles as a tech demo; use the
engine, extend it as needed; deliver one self-contained HTML file; then a one-page candid
evaluation of the engine (used/not used, engine work you wrote ranked by output saved, engine
changes, bugs and wrong docs, source you had to read, fidelity limits, testing, what helped and
hurt, missing features by impact, the one change). The questions get adjusted as patterns show. Since 2026-10-16 the agent starts from
`START_HERE.md`'s "Make a game" prompt: `docs/MAKE_A_GAME.md` and the starter game, ending with
the guide's engine feedback section, which feeds this log.

**Asset store lines** (the store's S3, 2026-10-15; the user pastes them into the template). Each
game's answers count toward the store's critical mass (`docs/AGENT_ASSET_STORE.md` §13): a need
is met when the game placed, forked or derived a store entry instead of making it from scratch.
1. Before you make a prop, material or clip, `assets shelf=prop` (or `shelf=clip`) lists the
   engine's asset store and `assets find=words` searches it (`store/README.md`).
2. Assets you looked for: one line each, the query and the id you used, or `none`.
3. Up to 5 things you built that another game could reuse: the file and one line each.

The user flags the store entries each game used on a per-game review page (`scripts/
review_page.py` with a `flags` manifest): looks, feels, reads, works or broken (§7).

**Cost** is counted end to end from the agent's transcript (model calls, tokens read, weighted
cost at cache reads 0.1, cache writes 1.25, visible output 5; hidden reasoning is not recorded).

## Tally: 28 builds (my-game-matrix, 2026-11 to 12)
Twenty-eight games agents built on this engine for 52in1, each with its evaluation. What they asked
for or worked around, most first, and where it stands (2026-12-31):

| Asked for | Status |
|---|---|
| A game must own its screen, menus, camera, input and pause without threading them through `App::frame` | **done**: `Game::screen`, `InputFrame::raw` |
| Audio: music, a sequencer, separate volumes, a reverb, sounds of the game's own | **done**: `sound/*.toml`, `Game::SOUNDS`, `[sound]` in rooms |
| Saves, start again, next level | **done**: `keep`/`restore`, `sim.play_scene` |
| Rounds on 52in1 for a game on the hook | **done** side by side and against ghosts (`Game::score`), and in one world (`Game::SEATS`) |
| Failures only logged (a missing prop shows as magenta) | **done**: `warnings` in every tool's answer |
| Pathfinding closes 1 m doors, floors only at height 0, a silent None | **done**: `nav.rs` |
| A bot that remembers; `play ticks=` stepping first; level files read only from the root | **done** |
| Free captures (`camera eye= at=`) | **done** |
| Several sets in one scene, each with its own fog, culling and view | **done** (2026-12-31): `sim.add_set`, `enter_set` (`games/sets.rs`) |
| A shared world on the hook, and several pads on one screen | **done** (2026-12-31): `Game::SEATS`, `sim.players()` |
| Something to click: buttons of a game's own, a tap as a click, a pad that goes from one to the next | **done** (2027-01-01): `Screen::button`, `button_at`, `spot`, `raw.taken` (`pav_ui/src/pointing.rs`) |
| A game where nobody walks (a hidden puppet under a boulder) | **done** (2027-01-01): `player = false`, the `pairs` template |
| Models of the game's own in every build | **done** (2027-01-01): `Game::MODELS`, `GAME/<key>/<name>` |
| A browser check that isn't a frame a second, with flags that work | **done** (2027-01-01): `scripts/page.py` |
| Engine source read to find what to call | **done** (2027-01-01): `pav api` |
| A first-person or shoulder camera: one's own head in the picture, walls cut away, what is in hand | **done** (2027-01-01): `Camera::look`, `sim.over_shoulder`, `Screen::hold` |
| Voices (ten of 24 wrote a formant synth) | **done** (2027-01-01): `wave = "voice"`, `SimEvent::speak` |
| A motion clip played by hand on a character, without guessing flags | **done** (2027-01-01): `sim.play_clip(id, clip, Motion::Once)` |
| Crowds: bodies that lock or fling each other, and cost a frame | **done** (2027-01-01): circles that give way (`character::weave`), a tenth of the cost |
| A flash of one's own colour and size; things that last a moment; shots that don't stun | **done** (2027-01-01): `SimEvent::burst`, `Spawn::lasting`, `knockback: 0.0` |
| Balancing by a rebuild per number | **done** (2027-01-01): `play bot=true seeds=10 vary="bow.cost=40,50,60"` |
| Playing a page in real time to see its end | **done** (2027-01-01): `page.py .. bot=300 shot` |
| What happened in a bot's run, and when (prints added to the rules, taken out again) | **done** (2027-01-01): `play bot=true log=true` |
| A level's misspelt key that changes nothing and says nothing | **done** (2027-01-01): refused, with the line and the nearest name |
| Something to carry, from one place to another | **done** (2027-01-01): `sim.carry`, `let_go`, `carrier` (`games/carry.rs`) |
| Split screen | **done** (2027-01-01): `Screen::split` (`pav_view/src/split.rs`) |
| A build after every edit: minutes on few cores | **done** (2026-12-31): incremental, seconds |
| Music that follows the game, a bot that can steer a boat | **done** (2026-12-31): `Game::ambience`, `Sim::stick_to` |
| Vehicles on uneven ground; a boat; rivals and a game's own steering; riders seen in their seats | **done** (2026-12-31): `vehicle.rs`, `Sim::drive`, `drive_to`, `seats`, `route` (`rooms/harbour.toml`) |

## The same game with and without the engine — 2027-01-01
Two agents of the same model (Sonnet) had the same brief, a tower defence of ten waves in one HTML page for mouse,
keys, pad and touch: one on this engine, one from nothing (it took three.js). Both delivered, and a bot
won both games ten times of ten.

| | From nothing | On the engine, 2026-12-31 |
|---|---|---|
| Time | 11 min | 61 min |
| Tokens | 191,000 | 345,000 |
| Tool calls | 35 | 100 |
| Page | 0.6 MB | 17.8 MB |

It looked as good either way (better creatures and light here, a better road and HUD there). **Of the 61
minutes 9 were thinking and writing and 51 were waiting:** 17 for a browser at a frame a second (our page said to
run it in software), 10 for pages (three minutes each), 15 for builds and tests, 6 asleep meanwhile. And 290 KB
of engine source were read, a third of them to get a click into a game, which ended in a patch of `pav_app`.
What came of it is in the table above; the numbers now: a page 10 seconds after an edit, a browser check 7,
twenty bot games one, no source to read for a click. To be run again.

**The second time** (2027-01-01, after the work above; another fresh agent of that model, the same brief): 71
minutes, 315,000 tokens, 98 calls. No faster by the clock, which says little: another session had the machine at a
load of 40 to 126 on 32 threads, so a rule's edit took it 30 to 180 seconds instead of 6. What its timeline says:
6 minutes were its own, the game was playable after 9 and won by its bot after 11; then an hour went into
- **a fault of ours**: raiders on a narrow road flung each other off it or locked up at the bend, and half the
  bot's runs never ended. It read `character.rs` and took their colliders out of the world. (Crowds are circles now
  that give way to one another; its game runs without that, 20 of 20.)
- **balancing**: ten rounds of edit, build, sweep and test. (`vary=` plays six settings on ten seeds in under a second.)
- **the page in real time**, twice ten minutes, for a picture of the eighth wave and the end. (`bot=` takes 20 seconds.)

It read 174 KB of source instead of 246, and 58 KB from `api`. Its other points are fixed too: the pause button over
a game's corner on touch, the pad starting on whatever came first, `room_check` passing over broken models, a run's
score in a sweep, `page.py` finding its Playwright.

## Tally of the first test game
| Asked for | Games | Impact | Status |
|---|---|---|---|
| A supported second-game path: a `Game` hook for step, frame, view and HUD instead of editing `sim.rs`, `frame.rs`, `build.rs` and `app.rs` | 1 | high | **done** (2026-10-16): `pav_core::games` (step, HUD text, status, bot), the starter game, `docs/MAKE_A_GAME.md`; drawing and HUD widgets still mean view or app code |
| Entities, shots, health and AI that don't require rapier (`health.rs`, `projectile.rs`) | 1 | high | waiting |
| A single-file web build (gzip + inline) | 1 | high | **done**: `scripts/build-web.sh --single-file` |
| Primitive-part models drawn per frame from game state (props can't be) | 1 | medium | **done**: `pav_view::assets::emit_asset` (plan row 4.1) |
| Stock HUD widgets (bars, radar, off-screen markers, boss bar, banner) | 1 | medium | **done** (2026-12-31): `games/screen.rs` (no radar) |
| Data-driven sound bank (`pav_audio::sounds_for` is a closed match) | 1 | medium | **done** (2026-12-31): `sound/*.toml`, `SimEvent::sound` |
| Per-scene default camera on `load` | 1 | medium | waiting |
| HUD visible to headless capture | 1 | medium | **done** (2026-10-19): captures draw the game UI (a hook game's HUD lines too); `ui` reads it as text |
| Open top-down map data (roads, water, spawns) | 1 | low | waiting |
| Continuous-play and top-down map captures | 1 | low | waiting |

| Engine part | Used | Skipped |
|---|---|---|
| `Sim` (rewind, `state_hash`, snapshot), `pav_render::Scene`, particle presets, `pav_audio` synth, `pav_tools` capture/repl/input, the wasm shell and egui, `Rng`/`InputFrame`/bindings | 1 | 0 |
| rapier entities, `character.rs`, `nav.rs`, `health.rs`, `projectile.rs`, `vehicle.rs` helicopter, `course.rs`, `zones.rs`, `stealth.rs`, `ai.rs` | 0 | 1 |
| Rooms/TOML, puppet, moves, clips, the asset and creature studios (props, format 2) | 0 | 1 |

## Games

### Sky Ferry, a platformer seen from the side — 2027-01-01
- **Result:** run and jump, a ferry, hazards, coins, a checkpoint, an end; two players on a split screen, its own look; the next day shorter, heavier jumps, fewer
  lives and a boss to be jumped on three times. Its bot wins every seed for one and for two; a phone in emulation too.
- **Agent:** the outside auditor (Astra, ultra), from `docs/MAKE_A_GAME.md`. **5 minutes 8 seconds** to the first page that plays, **5 minutes 30** for the changes, two failed builds of the page among
  them. Read: the guide (5,600 tokens), the starter (4,600), the room template (4,900), six looks into the API (3,400). Its rules are 2,000 tokens.
- **Verdict (agent's):** the camera and the hook bore a wholly different kind of game without a change to the application; gravity, jump, platform and colours were changed without a build.
  What was dear: finding out why a jump fell short (positions sampled by hand), and a map that only knows the floor from above.
- **Fixed the same day:** `play trace=N`, `play side=true`, the numbers of a jump together in the guide, honest build times and what to do when the linker misses a symbol, a message on each
  player's own part of a split screen, labels that stay in the picture.

### Tide Bell, an errand for two — 2027-01-01
- **Result:** a quay and a vault across the water, a keeper who remembers what she has told you, a bell to carry over and a door it
  opens, a beetle, a gesture and a sound of its own; one or two players, by keyboard and controller. 7,900 characters in five files.
  Its bot wins 10 of 10; 58 to 60 fps in Chromium, no errors, no requests.
- **Agent:** the outside auditor (Astra, ultra), from `docs/MAKE_A_GAME.md` alone, as a part of round nine. **8 minutes 27 seconds** from
  the first build to the finished page checked in a browser, other checks of the audit in between; four builds were 220 seconds of it. (The
  two tower defences before the work of 2027-01-01 took 61 and 71 minutes.)
- **Verdict (agent's):** sets, input, HUD, automation and the page carried the work; without the engine it would have made a much smaller
  game. What it had to guess: how to carry a thing between places (it made the bell anew in each), and that what `sim.say` shows is
  not in the tools' answers, so that a conversation had to be read in a browser.
- **Checked and fixed the same day:** `sim.carry`; `play` tells `said`, and `ui` and captures draw it; `anim_edit` answers in brief (one look at a
  clip was 26,000 characters, more than the whole guide); a recording whose only difference lay in the room left behind passed for the same.

### Hollow Light, a first-person escape — 2027-01-01
- **Result:** a keep in the dark seen through one's own eyes: a lantern to shutter, a crossbow, hounds, spiders and
  watchers that move while nobody looks, three ember stones, a locked cellar and a barred vault. 1,436 lines of rules,
  400 of level, 130 of sounds, its own models. Its bot wins 100 of 100, standing still loses 10 of 10, 59 fps.
- **Agent:** Opus in a worktree of its own, from `docs/MAKE_A_GAME.md` only. 44 minutes (38 of them waiting, on a machine
  at load 30 to 50), 88 calls, 322k tokens; playable after 14 minutes, the rules compiled at the first try.
- **Verdict (agent's):** camera, hands, mouse look, lights and sounds were all there as data; a log of the run would
  have helped most.
- **Checked and fixed the same day:** the view leapt as the mouse was taken; a page on a phone asked for the pointer;
  a 2 cm flame lit a room as a lamp does (a glowing part now lights as much as it is large); `say` covered the game's
  own headline; the pause menu listed the engine's tools; a pad's first press on a title did nothing; `pav api`
  lacked `world.rs` and `buttons`, and nothing said R2 is `USE`; objects without a name were `object ''`.
- **Found while checking:** `[[objects]]` for `[[object]]`, or any misspelt key of a level, was passed over in silence;
  a fixed fence counted as the square it would sweep, so nobody walked near it.
- **And then:** light past the nearest few lamps shone through walls; walls stop it all now (`pav_render/src/walls.rs`).

### Capital Strike, from Jungle Strike (1993; SNES, Genesis) — 2026-10-12
- **Result:** one mission over Washington. Gun, rockets, homing missiles, flares and a dash;
  armour, fuel and ammo; winch rescues; a motorcade escort; SAMs, AA guns, tanks, gunships and a
  three-phase boss; loadouts, difficulties, checkpoints, radar and a procedural soundtrack.
  `ai-hub/games/Jungle-Strike-Capital-Strike-2026-10-12-model-unknown.html` (9.8 MB); source as a
  patch series against `6618522` in `ai-hub/sources/`.
- **Agent:** Sonnet at medium effort, a subagent in its own worktree of this repo.
- **Cost:** 1.65 h, 170 model calls, 54M tokens read (context grew from 56k to 485k), about 6.5M
  weighted; 106k tokens of visible output. About 4,270 lines written, 3,965 of them game code
  inside the engine crates.
- **Verdict (agent's):** the renderer, wasm shell, audio synth and headless tools carried the
  visuals and the first wasm build ran; the gameplay half didn't help a non-RPG, non-physics game,
  so 4,000 lines went into a game layer with no engine facility, and the packaging was all its own.
- **Checked:** the claims about `vehicle.rs` and `health.rs` hold (rapier-bound; no weapons,
  damage or fuel), and AGENTS.md now says so. The game didn't touch props, format 2 or the studios:
  its units are SDF and cube parts drawn in code, because a prop can't be drawn from game state.
- **Acted on:** the single-file web build (every test game needs one), the AGENTS.md wording, and
  the asset plan's row 4.1 now includes drawing a library asset from game code. Everything else
  waits for a second game.
