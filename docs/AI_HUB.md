# Shardfall on 52in1

How Shardfall takes part in 52in1 (https://52in1.com; the repository is
`michaelcrosato/52in1`): its sessions (AI Hub Session Protocol v1,
https://52in1.com/lib/hub/README.md), its wall and the player's settings (AI Hub Catalogue v1,
https://52in1.com/lib/hub/catalogue.md) and its languages (AI Hub Languages v1,
https://52in1.com/lib/hub/languages.md; how the game does that is `docs/LANGUAGES.md`).
Players know the hub as 52in1: whatever a player sees says 52in1, never AI Hub (the protocol's
own name).

## The page
`scripts/build-hub.sh --model NAME [--effort LEVEL]` builds the browser game and packs one page,
`target/hub/pages/shardfall.html`, that plays every way the game plays together: the hub picks
the online mode each round from its `hub:multiplayer`. `scripts/pack_single_html.py --hub
web/hub.json` writes the hub's head:

- the session client (`web/hub/session.js`, the hub's own file, unmodified: client 1.6.0) as the
  first script, right after `<meta charset>`;
- the catalogue's tags from `web/hub.json` (name, tagline, description, theme colour, type, genre,
  tags, controls, harness, `hub:webgpu`), `hub:model` and `hub:effort` from the command line
  (the model that wrote the build, as its maker names it: never written into the repository),
  the emblem as the icon (an SVG, made in the packer);
- `hub:players`, `hub:multiplayer` (`parallel 1-4, ghost 1-4, shared-world co-op 1-4, shared-world
  versus 2-4, moments 1-4, same-screen co-op 2-4`), `hub:saves`, `hub:play-start` and
  `hub:dualsense`;
- the session tags (shared world as the mode when nothing says which, 1-4 players, goal, how-to, 8
  minutes), each online mode's own goal, and one tag per challenge: `hub:moment`, `hub:short`,
  `hub:medium`, `hub:long` (`challenges` in `web/hub.json`; a test keeps them equal to
  `game/trials.toml`). What each tag may say is the hub's checker's business: the packer writes them
  as they are, and `scripts/hub-package.sh` runs the checker;
- the `game-lines` block (`pav lines`), then the fonts as `font-NAME` blocks before `</body>`.

`web/index.html` holds the page's bridge to the client (`window.shardfallHub`): it connects as
the page loads with every online mode the page names, keeps the hub's events for the game, and
passes the game's calls on. As a safety net, a copy whose frame is too slow to answer time-up
within half the grace period reports its last standing from the page. Outside a session (no
client, or not in the hub's frame) it does nothing and the game opens on the Pavilion's plaza,
as it does anywhere.

## On one screen: same-screen co-op
Outside a session the game itself offers co-op on one screen (`pav_app::couch`): a controller
that is not the player's own shows "✕ Join"; Cross or Options there adds a hero for it (the
shared world's party, at the hero's level: Kestrel, Ysolde, then the Wanderer), and holding
Options takes it out again. The pause menu's *Play together* tells of it, and there the first player says whether they have
a controller or the keyboard and mouse, when every pad is for somebody else (`Input::keys_first`). A game of the hook with `Game::SEATS` has the same with nothing to write, or a picture for each (`Screen::split`:
`split-screen` in the catalogue). In Shardfall the camera keeps the whole party in its picture and draws back as it spreads (`CameraRig::take_in`), and
a player who strays too far for that is brought back beside the hero. Local
players fight and level up; they have no windows, so their heroes are dressed for their level, spend
their points and wear what is better by themselves, and the rest of what they find goes to the
hero's bag. In a session the hub's own modes play instead.

## The player's settings
In 52in1 the game finds the player's settings at `window.AIHubSettings` (the hub's companion
script puts it there on every game page, in a session or not); the bridge hands them to the
game as JSON (`hub::settings`), and again whenever the player changes them over the game.
`effects` and `music` multiply the game's own two volumes; the hub applies the master volume and scales every rumble by `vibration`
itself. Outside 52in1 there are no settings and the game plays as it is.

## The DualSense
The hub holds the controller; the game reads what the player allows through
`window.AIHubSettings.dualsense` (the page's bridge, `window.shardfallHub`) and never opens it
itself. Each extra adds to a control that works on any pad and on keys; the page's
`hub:dualsense` names them, each once, in the catalogue's order: `light bar, adaptive triggers,
haptics, motion, touchpad, speaker, microphone` (`web/hub.json`; the packer refuses a name
twice).

- **Light bar, adaptive triggers, haptics, touchpad** (`pav_app::pad_fx`): the hero's life on
  the light bar, R2 stiff while its skill can't be cast, short rumbles that say something, the
  touchpad's press opens the map and a swipe turns the hero's panels.
- **Motion** (`pav_app::motion`): Shardfall does its own motion aim, so while its Motion aim is
  on it reads `gyro` once a frame (`shardfallHub.gyroY`) and the hub leaves the right stick
  alone. Turning the controller left (`gyro.y` +) turns the pad's aim left on screen, by gyro x
  the frame's seconds x the sensitivity (Low 1, Medium 2, High 3), on top of the stick: a pushed
  stick gets the turn added from the push on (letting go drops it); at rest the aim follows the
  hero's facing turned by the controller's turn, and once the controller has been still for
  0.4 s with no skill held that offset eases back to nothing (a nudge for the next attacks,
  never an aim left behind). Turns under 2 degrees a second (a hand's tremor, a sensor's drift)
  add nothing. Settings shows Motion aim (on by default
  when the player's 52in1 Motion aim is) and its sensitivity while a DualSense is connected;
  without `motion` the row shows off with a line saying 52in1's Settings allow it. With the
  game's Motion aim off it never reads the gyro, so the hub's own Motion aim (if the player has
  it on) turns the right stick again half a second later; a line under the row says so.
- **Speaker** (`pad_fx::speaker_cue`, the page's `shardfallHub.speaker`): with `speaker`
  allowed and the game's Controller speaker setting on (its default), the page makes its own
  AudioContext on the first cue and asks `openSpeaker(ctx)` once; into the node it gives it
  synthesizes three short cues, on top of the game's own sounds, for the player's own hero
  (its potions going down, its level going up, a rare or unique item it was the nearest hero
  to): a potion drunk (three rising gulps), a rare or unique item picked up (a two-note chime, a
  four-note arpeggio with a shimmer) and a level-up (a short fanfare), at the game's effects
  volume x 52in1's. A `null` node plays nothing more (asked again when the player's settings
  change), and a speaker that goes away and comes back is asked for a fresh node. Without `speaker`
  (it needs a DualSense on a cable and the microphone allowed) the row shows off with a line
  saying where 52in1 allows it. The page's one AudioContext serves the speaker and the microphone.
- **Microphone: Shout to roar** (`pav_app::voice`, the page's `shardfallHub.shout`): a loud
  shout casts the hero's War Cry, as a press of its button on the skill bar does, when War Cry
  is on the bar (Kestrel starts with it as her fifth skill; others can put it there from level
  6), alive, off cooldown and affordable; otherwise nothing happens, and the bar's button works
  as it always did. Not DualSense-only: the hub gives the DualSense's microphone on a cable and
  the device's own otherwise, so it plays on any controller or the keys. Settings' Shout to roar
  row shows whenever the game runs in 52in1. Only once `mic` (the player allowed games the
  microphone, 52in1's Settings, under Sound) is the row live, on by default (`Prefs::shout_roar`
  None follows `mic`); before that it shows off, greyed, with a line saying where 52in1 allows
  it, or, while `micLater` (allowed after the game opened), to open Shardfall again; while
  `muted` a line says the controller's mute button has it off. The game never asks for the
  microphone until then. With the row on and `mic` true, the game tells the page so every frame
  (`shout(on)`); the page asks 52in1's `openMicrophone()` once (never `getUserMedia()` first; a
  `null` stream is asked for again only when the player's settings change), feeds the stream
  through an AnalyserNode (into the speakers at no volume; the track is asked to turn the
  browser's gain control off, so a shout stays louder than talk) and hands what came in since
  its last look, every 30 ms and every frame, to its ear (`window.shoutDetector`, a script
  block of its own). The ear weighs 20 ms blocks: a shout is 0.25 s of them that are voiced (a
  vowel repeats itself at a pitch; a breath, a cough or a fan is noise), steady (within 8 dB: a
  laugh comes in "ha"s, a cough falls away) and loud, all but one block: at RMS 0.05 (-26 dBFS,
  which a quiet room or the game's sound through the speakers doesn't reach) and at 1.6 times
  the louder of two levels, each the 90th percentile of its blocks: what it heard in the 3 s
  before the last 0.25 s (so music, or a voice that gets louder, raises the bar within a
  second) and how loud the player talks (the last 15 s of voice: silence, noise and a steady
  background stay out, so a pause however long doesn't move it). A cry is judged against the
  bar it began at: while a sound is over that bar, and for 2 s once it has held there for
  0.25 s, its blocks wait to join the 3 s level, so a cry that wavers or dips at first is still
  heard when it holds (once in that time); and all of a held cry, until it falls back under the
  level the bar was set from, stays out of the talk level, so a shout (a test shout, a long
  "aaah") doesn't raise the bar for the next. One counts, then 1.5 s pass, and the sound has
  been under the bar, before the next; none in the first 1.5 s or while `muted`, and in the
  first 8 s, with little talk heard yet, all of the 0.25 s must be loud and within 6 dB; a
  sound that loud out of the blue (the first words out of silence, music starting, a voice
  suddenly 6 dB louder) can count once before the ear has heard it. The floor is the
  trade-off: on a microphone ten times quieter than usual (talk around RMS 0.005) a shout only
  4x over the talk stays under it, while a full shout (about 10x) is heard. The analyser holds
  0.7 s, so slow frames lose no shout.
  Known limits, measured by an adversarial tester on made-up sounds and left as they are (a
  loudness ear can't be perfect, and a stray roar only casts a buff): a shout needs about 0.4 s
  of sound in all (Settings says "hold a loud shout for about half a second"; a 0.3 s "HEY!"
  is missed); after a loud held sound the next shout counts only about 3 s later (War Cry's own
  cooldown is longer); a tone that comes back every 3.5 s or more (an alarm, a phone) can count
  each time; very animated talk can make a false roar about once a minute or two; a voice that
  drops 6 dB needs 20-30 s before a 4x shout clears the remembered talk; a strong tremolo or a
  low growl is often missed; a fast compressor left on in the microphone's chain hides shouts.
  Measured on real voices (2026-11-18; neither the audio nor the harness is shipped or
  committed: they sit in the git-ignored `.cache/voice` and `target/tmp/voice_test`): talk
  read by eight LibriVox readers and a seven-reader LibriVox play (public domain), shouts cut
  from 40 Freesound previews (CC0 and CC BY 4.0; 61 takes of 0.3-3 s), spliced into the talk at
  its pauses 6, 10 and 14 dB over the talk's active level. In 75 minutes of talk (56 read
  straight, 13 clips of 90 s, some over a game bed or a fan) no shout was heard, in Node and,
  on the clips, through Chromium's real capture of the page (at the readers' level, 0.035
  RMS; see the independent check below for louder talk). Shouts heard, each alone after
  20 s of talk (488 a level) or one every ~10 s among talk (64 a level): +14 dB 85% and 83%
  (before this ear 67% and 64%), +10 dB 69% and 55% (54% and 31%), +6 dB 19% and 6% (8% and
  5%); through Chromium, one every ~10 s, +14 dB 81-83% (66%) and +10 dB 58% (41%). Held cries
  do best (80% at +10 dB, 89% at +14), short ones under 0.65 s (39%, 73%) and shouted words
  (56%, 79%) less well; the bar sits about 9 dB over the talk's level (1.6 times its 90th
  percentile), so a +10 dB shout from a reader whose loud syllables reach far over her usual
  level stays under it. An ear that opens in the middle of talk counted a loud word in its
  first seconds in 1 of 488 such starts (as before; the stricter first 8 s keep it there). A
  lower bar (1.5 times) hears more shouts alone but makes false roars in the read talk and the
  made-up checks; so does judging steadiness against a cry's median instead of its peak.
  An independent check of this ear found where it does make false roars, all rare: on a hot
  microphone (talk at 0.15 RMS, loud words clipping) one exclamation in the play counts, about
  once in 50 minutes (the ear before it: none); a loud sound held over a steady music bed that
  was already playing when the ear opened can keep the talk level from being learned for most
  of a minute (4 false roars in 80 minutes of talk over such a bed; before: none); and ears that
  open in the middle of talk count a loud word in the first seconds somewhat more often at loud
  levels (21 against 9 in 852 starts at talk 0.15). A cap on how long a loud stretch counts as
  a shout fixed the music-bed case but broke shouts over a bed, so it was left out: more shouts
  heard was judged worth these rare stray roars (War Cry is a buff).
  All of these are worth checking with a real microphone and a DualSense.
  Chrome's own gain control: 52in1 opens the microphone with `audio: true`, so gain control is
  on, and Chrome won't turn it off on an open track (`applyConstraints` says yes and leaves it
  on). Measured on Chrome's capture of `scripts/make_voice_wav.py`'s voice, it lifts talk's
  loudest 20 ms blocks to a shout's level (talk's loudest 1% at 0.22 RMS, a shout's quietest
  tenth at 0.20; without it 0.10 and 0.16), and the ear heard none of the shouts. So once
  52in1 has given a stream, the page lets it go and opens the same device again (its
  `deviceId`) with gain control off, echo cancellation and noise suppression kept (Chrome keeps
  one processing setup per open device, so 52in1's goes first); if that fails it asks 52in1
  again. That reopen is the page's only `getUserMedia`, always after `openMicrophone()` has
  given the microphone. Through 52in1's own hub and Chrome's real capture (`hub_live.mjs
  --voice`), the ear then heard 6 of 6 shouts and nothing else.
  `node scripts/shout_check.mjs` runs the ear in Node over made-up sounds (silence then a shout;
  talk at RMS 0.02, 0.05 and 0.1, with pauses; shouts 4x over each; a quiet microphone; music
  beds, tunes, accents and choruses; claps, coughs, laughs and breaths; muting; slow frames;
  on-and-off talk with pauses of 3 to 90 s; the game's sounds in a quiet room; a test shout
  while it warms up; long "aaah"s; a voice that gets louder; a long cry, then a shout 10 s
  later, and cries that waver at first, twelve voices each; `--sweep=N` many voices, a rate:
  talk's drawn-out, stressed syllables come close to a shout, and about one per 20 minutes of
  talk counts). The game takes the shout (`shout()` returns it and clears it, and drops one
  older than a second) and, while the player can play (no menu, a game scene with a hero),
  presses War Cry's slot's button (the same input bit as the pad, the keys or the mouse) for one
  frame; once War Cry's cooldown starts it shows "Roar!" (`hud.roar`) and tells the page
  (`shardfallHub.roars` counts them; `shoutsHeard` lists the shouts the page heard, taken or
  not, and `hearing()` its level and threshold). The row turned off, or `mic` taken back (the
  page listens to the hub's `change`): the page stops the stream's tracks and disconnects.
  `pad_check.py --dualsense` plays Kestrel with a stand-in microphone (a tone, loud 0.5 s every
  4 s) and counts the asks, the shouts and the War Cries; `hub_live.mjs --voice=` plays a
  made-up voice through Chrome's real capture ("Testing").
- Natively there is no hub: no motion aim, no speaker, no microphone, no rows.

## A round
`pav_app::round` (the app's side) and `pav_core::arpg::round` (the game's):

- **No title, no menus.** In a session the page opens straight into the round: the title
  screen, the pause menu, quitting and the tools are off. The hub's card is shown over the game
  (`hub:session-goal`, `hub:session-howto`).
- **The world.** When the hub has said who plays (`info`), the round's world is built (the scene
  `round/<character>`): depth 1, a fresh hero per player, every level built from the round's seed
  and its depth alone (`Game::round_seed`), so every copy has the same levels. In a shared world
  the heroes differ (seat 0 Wanderer, 1 Kestrel, 2 Ysolde, 3 Wanderer); where players race side by
  side or against ghosts all play the Wanderer: the same start, the same chances. The settings are
  the game's own on every copy: nothing a player tuned goes along, and there is no rewinding. Then `ready()`, with no key press.
- **The start.** The world holds still until the hub's clock reaches 0 (a countdown shows), then
  plays. Before the start a copy only clears its frame: the card covers it, and the hub's test
  loads up to four copies on one machine, which must all be ready within 20 seconds.
- **The end.** On `end` the game stops: no input, no sound, nothing sent.
- **The way is down.** A round has no portal home and no way to town, which would take a whole party
  out of the level; what counts is the deepest level reached.
- **Logic apart from drawing.** The round (the hub's events, the player's input out, the world's
  ticks, reports) runs every frame and, in the browser, every 50 ms between frames too
  (`App::tick_round`), so a copy whose drawing falls behind keeps its round and its traffic on
  time. The browser build waits for animation frames rather than polling once its graphics are
  up: same-origin frames share one thread, and a polling copy starved the others.
- **A software GPU.** On a CPU adapter (SwiftShader, lavapipe: the hub's test machines) a round
  draws at low quality, at a small render scale, with no shadowed lights. Chrome's SwiftShader
  still takes 0.5-1 s a frame (4-5 s for the first, while it compiles), whatever is switched off:
  the logic above is what keeps a round right there.

### Challenges: "Clear each moment's goal before its time runs out"
A round deals three moments (3-15 s each), or one short, medium or long challenge, each loaded
afresh: `info.moment` names one of `game/trials.toml` (`pav_core::arpg::trials`, the scene
`trial/<id>`): a stage of its own or a designed level, a fixed hero, one goal (defeat, survive,
collect, reach, break, slay, descend, or as many as you can), the same on every copy (built from
the round's seed and the trial's name). The game decides inside the simulation; the copy reports
`result({ won, time, score, target, label })` once, the moment it is decided, or as it stands at
time-up (the page reports it itself if the frame is too slow), then holds the world still. Outside
the hub the plaza's hourglass plays them one after another until three are missed (the scene
`trials`), a little faster each time, and keeps the best run. `pav_core/tests/trials.rs`: the bot
clears every moment on most seeds, and standing still clears none.

### Parallel and ghost: "Descend as deep as you can"
Each copy plays its own round from the same start. Progress about once a second: the score is
depth x 1000 + kills (`round::score`), the label `session.progress` ("Depth 3, 41 kills") in the
player's language. At time-up the result (`score`, and the depth and kills as stats).

Ghost (`pav_app::ghost`): each copy sends its hero's look once (the puppet definition, weapon
included) and thirty times a second where it is and its pose (`PuppetState`, zeros left out: under
900 bytes, unreliable). The others are shown between two reports, as far behind as the latest of
the late ones came, so lost and late packets don't show; past the last report they keep going for
0.16 s. They are drawn on the same depth with the seat's colour and the player's name over them,
as view objects (`ViewBuilder::extra`): this copy's world never sees them.

A game of the hook (`pav_core::games`) plays both modes the same way with nothing written for it:
its page's own scene from the round's seed, `Game::score` as progress and result, its own end (a
win or a loss) as the round's.

### Shared world: co-op "Clear the depths together", versus "Slay more monsters than the others"
All players' heroes in one world, run by the host (`pav_app::coop`, `pav_core::arpg::party`):

- **The game.** Besides the game's own hero, `Game::party` holds the other players' heroes, each
  with its own profile, entity and respawn timer. Their input, casts, pickups, respawns and kill
  rewards run as the hero's by swapping the member into the hero's place (`with_member`), so every
  rule written for one hero holds for all. Monsters go for the nearest living hero, with a flow
  field per hero; the kill counts for whoever made it; every hero gains the experience; drops
  fall once and go to whoever picks them up. Travel takes the whole party down.
- **The network** (`pav_app::net`, bytes in `wire.rs`). Every copy steps the same world with the
  same inputs, so what travels is inputs: the host's ticks (each seat's input, how many of the
  player's own it used, who leaves) and a guest's inputs, each said again until the other side has
  them, 32 times a second, unreliably, under 1,100 bytes. Nothing waits for a lost packet; a guest
  far behind gets the stretch it lacks once, reliably. The host steps on time whatever has come: a
  player whose input is late keeps doing what they did, one whose inputs bunched up catches up two
  at a time. A guest shows the world 4-16 ticks behind the newest it has, a hair faster or slower to
  stay there. The host's world hash goes along every two seconds. A copy that differs says so, and is sent the host's world as it stands (packed, 90 KB in pieces): it goes on from that, one with the others again within a second or two.
- **A player's own hero answers at once.** On a guest's copy it is played ahead of the world by the
  same code (`pav_core::arpg::ahead`), against the world as it stands, touching nothing in it; when
  the world, having used the same inputs, has it elsewhere, it is taken from there again and slides
  over the difference. Its steps, swings and rolls sound when they happen, not when the world has
  them.
- **How it looks**, by the hub's own test (`lib/hub/smooth.js`, 150 ± 50 ms, 5% lost): others stand
  still in 0-1% of the frames (15% passes), no jumps, 54-90 ms behind what the network took (250).
  Every copy says where it draws each player (`AIHub.drawn`).
- **Any game.** One of the hook with `Game::SEATS` plays the same way (`games/players.rs`): the same
  ticks and packets, its players' characters in place of heroes, its own `score` and `outcome` as the
  round's result. Its guests play a copy of the whole small world ahead for their own character.
- **Seats.** The first player plays the game's own hero, the others are party members; each copy
  shows its own hero (`Sim::viewer`, outside the shared state). A host with no player of its own
  (the hub's server) runs the world and draws little.
- **Leaving and the end.** The host marks a player's leaving in the bundle (their hero leaves at
  that tick on every copy). The host finishes the round: at time-up, or when the party reaches
  depth 4 (`coop::GOAL_DEPTH`). The hub says how the round plays (`info.play`): in co-op every
  player shares one place in the standings and `won` says whether the party got deep enough; in
  versus the standings go by kills, most first. The kills are the scores either way.

## Saves
AI Hub Saves v1 (`pav_app::save`): `shardfall_save` holds the hero and the others in the hall,
`shardfall_best` the best run in the trials; `hub:saves` names both, and settings are under
`shardfall_prefs`, which stays on the device. The hero is written at every step forward, at once
(a level, a find, a purchase, a skill, a place), every ten seconds while anything else changes, and
as the page is hidden; never before play, and never a trial's or a round's hero. What the storage
refuses stays the player's in any scene, is tried again each second, and the player is told. A save of a newer
build, or a damaged one, is left as it is: the rift asks before a new hero takes its place, as the
menu does. A game of the hook keeps what `Game::keep` returns under `<key>_save`, and opened in Shardfall's
pavilion under `shardfall_<key>_save` (named in `web/hub.json` with the others, with a `*`: where a record can't be read, it stays as it
is and the new one goes to `<name>_2`).

## Testing
`scripts/hub-check.sh` plays the hub's own check (its `scripts/hub-check.mjs`) around the page (and
fails where the hub only notes that nobody was seen to move): every
online mode at 1 to 4 players on a poor network, the host leaving, a host with no player, every
challenge, and the game on its own. `--runs standard --players 2 --no-solo` is a quick one, `--soft`
draws without a GPU. The smoothness test needs 20 frames a second. The network itself is tested
without a browser: `cargo test -p pav_app net:: ghost:: -- --nocapture`.

In 52in1's own hub (its Wall, Settings, frame host and companion, as its settings test serves
them) with a stand-in DualSense for WebHID, `scripts/hub_live.mjs` plays Shardfall as a player
would and records what the hub sends the controller: the light bar's colours and the right
trigger's modes as HID reports, the rumbles, the right stick with Motion aim on (the hub turns it
only while the game doesn't read `gyro` itself), the touchpad, and the frame's permissions and
the game's asks for the microphone and the speaker before and after 52in1 allows them. Setup:

```bash
git clone -q --filter=blob:none --no-checkout --depth 1 https://github.com/michaelcrosato/52in1.git target/hubtest/52in1
cd target/hubtest/52in1 && git sparse-checkout init --no-cone
printf '/lib/\n/assets/\n/cloudflare/\n/scripts/*.mjs\n/scripts/lib/\n/*.html\n/*.json\n/*.js\n/session/\n/world/\n/friends/\n/game-night/\n/couch/\n' > .git/info/sparse-checkout
git checkout -q main && mkdir -p data games covers/shardfall
```

then write `data/games.json` with Shardfall's entry from `https://52in1.com/data/games.json`
(`path` and its build's `path` set to `/games/shardfall-v3.html`), copy the page there, install
Node's Playwright 1.63 in a folder of its own, and from that folder run `node
.../scripts/hub_live.mjs target/hubtest/52in1 OUT_DIR` (OUT_DIR/hub_live.json).

Shout to roar through Chrome's real microphone path: give hub_live a voice to hear.

```bash
python3 -I scripts/make_voice_wav.py target/hubtest/voice.wav   # 40 s: talk, five shouts 4x louder, quiet spells
node scripts/shout_check.mjs --wav=target/hubtest/voice.wav      # the page's ear on it, without a browser
# then from Playwright's folder, as above (the WAV by its full path):
node .../scripts/hub_live.mjs .../target/hubtest/52in1 OUT_DIR --voice=.../target/hubtest/voice.wav
```

The WAV maker prints the shouts' times and writes them to `voice.json` beside the WAV. With
`--voice`, Chromium's fake microphone plays the file in a loop (`--use-file-for-fake-audio-capture`,
beside `--use-fake-device-for-media-stream`), so 52in1's `openMicrophone()` hands the game that
voice through Chrome's capture and audio processing. Step 6 plays on until the stream has run the
recording through, and `voice` in hub_live.json holds the shouts the game took
(`shouts_detected`, their times since the stream came), the ones the page heard
(`page_heard_s`, since it began listening: frames are slow headless, and a shout the game takes
more than a second late is dropped), its level and threshold (`hearing`), and how they
line up with the recording's (`match`: due, matched, missed, stray; `match_best_offset` if the
file didn't start with the stream). The hero is the Wanderer, without War Cry: the test measures
hearing, not roaring.

Real sessions: `scripts/hub_session.mjs` (same checkout and folder) plays one round of each mode
the page declares through the hub's own session page, lobby, card, round coordinator, bridge and
results, with two players: two tabs on the local transport, and two browser contexts over the
real WebRTC mesh (`--relay=co-op,ghost`, the script standing in for the night's relay). It
records what each copy saw, the game traffic between them and the hub's standings
(`OUT_DIR/hub_session.json`). Two things it found about the hub, not the game: a seat whose only
WebGPU adapter is a fallback one (SwiftShader, headless) is dealt no `hub:webgpu required` game,
so the script tells the hub page its adapter is real; and the live wall's entry for Shardfall
carries no `multiplayer` or `moments` fields, so the live hub deals only shared-world co-op until
it scans a new page's `hub:*` tags (the script serves the entry as a scan would write it).

## The package
`scripts/hub-package.sh --model NAME --effort LEVEL --build vN` builds the page (`target/hub/package/
games/shardfall-vN.html`), takes the three screenshots with `scripts/hub_covers.py` (the opening
view on the plaza, and two guardians' fights as the bot plays them: 1920 x 1440 baseline JPEG at quality 90) and runs the hub's
checker on the folder. The package isn't committed here (it holds the build and its images). Then
`scripts/carry_translations.py`, a look at the covers, `scripts/hub-check.sh` on the page, and
`scripts/hub-publish.sh "what a player would notice"` puts it on the wall and in the Lab.
The wall holds Shardfall since the first package (2026-11-13 the checker found it there), so a
new package is a new build: `--build v2` (then v3...) names the page `shardfall-v2.html`, which
the checker files under the same slug, `shardfall`.
