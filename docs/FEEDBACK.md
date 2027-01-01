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
| Split screen | waiting |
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
