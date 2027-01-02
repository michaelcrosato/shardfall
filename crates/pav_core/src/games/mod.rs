//! Games built on the engine: the hook a new game implements, and the list of games.
//!
//! A game is a struct holding its rules' state (`Clone` and serde, like everything in
//! `SimState`) that implements [`Game`], plus a `build` function that makes its scene. One
//! line in [`GAMES`] and `load scene=<key>` starts it in the tools, the window
//! (`shardfall --scene <key>`) and the browser (`?scene=<key>`). `starter.rs` is the template
//! to copy; `docs/MAKE_A_GAME.md` is the guide. Shardfall (`crate::arpg`) predates this hook and
//! keeps its own.

use std::any::Any;
use std::collections::BTreeMap;

use anyhow::Result;
use serde::de::{DeserializeOwned, Error as _};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::entity::EntityId;
use crate::frame::{Ambience, SimEvent};
use crate::input::InputFrame;
use crate::sim::Sim;

pub mod carry;
pub mod pairs;
pub mod players;
pub mod screen;
pub mod sets;
pub mod starter;

pub use screen::Screen;

/// Every game the engine knows. `load scene=<key>` (or `<key>/<rest>`) builds it.
pub static GAMES: &[Entry] = &[
    entry::<starter::Starter>("Starter: collect every shard while slimes chase you (the template to copy).", starter::build),
    entry::<pairs::Pairs>("Pairs: turn over stones two at a time (the template where nobody walks).", pairs::build),
];

/// Still playing, won or lost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    #[default]
    Playing,
    Won,
    Lost,
}

/// A game's rules. Every method has a default, so a game implements only what it uses.
///
/// The engine calls `pre` and `post` once per tick (60 a second) from `Sim::step`; everything
/// else is read-only. While `pre` or `post` runs, the game is out of `sim.state.play`, so use
/// `self` for the game's own state and `sim` for the world.
pub trait Game: Clone + Serialize + DeserializeOwned + Send + Sync + 'static {
    /// The scene key that starts the game: `load scene=<KEY>`, `--scene <KEY>`, `?scene=<KEY>`.
    const KEY: &'static str;

    /// The game's own sounds and music: the text of a file with `[sound.NAME]` and
    /// `[music.NAME]` tables (`include_str!`), in the formats of sound/sounds.toml and
    /// sound/music.toml. Its names win over the engine's. Play one with
    /// `events.push(SimEvent::sound("name", pos))`.
    const SOUNDS: &'static str = "";

    /// The game's own models: the text of `<key>.models.json` (`include_str!`), an object of props in the
    /// library's format by name (`asset_edit action=schema`; `name`, `format` and `unit` cm go without
    /// saying). They are `GAME/<key>/<name>` in a level (`asset = `) and for `sim.put`, in every build.
    const MODELS: &'static str = "";

    /// How many can play together in one world, online on 52in1. With more than one the rules
    /// go over `sim.players()`, and `hud`, `screen`, `score` and `bot` are about `sim.me()`,
    /// the player whose screen it is (`players`).
    const SEATS: u32 = 1;

    /// Another player comes: their character. By default one like the first player's, beside
    /// where that one starts, in the colour of their seat.
    fn join(&mut self, sim: &mut Sim, seat: u32) -> Option<EntityId> {
        Some(sim.spawn_beside(seat))
    }

    /// A player goes; by default their character goes with them.
    fn leave(&mut self, sim: &mut Sim, _seat: u32, id: EntityId) {
        sim.despawn(id);
    }

    /// Before characters move: read the player's input and decide what the characters the
    /// game drives do this tick. A returned input replaces that character's own (its `ai`
    /// brain, or the player's keys for the player).
    fn pre(
        &mut self,
        _sim: &mut Sim,
        _input: &InputFrame,
        _dt: f32,
        _events: &mut Vec<SimEvent>,
    ) -> BTreeMap<EntityId, InputFrame> {
        BTreeMap::new()
    }

    /// After physics: the rules (pickups, damage, score, win and loss). Push `SimEvent`s for
    /// sounds and effects (`Coin`, `Pickup`, `Hit`, `Explosion`...).
    fn post(&mut self, _sim: &mut Sim, _dt: f32, _events: &mut Vec<SimEvent>) {}

    /// HUD lines: drawn at the top left of the window, returned by the `play` tool.
    fn hud(&self, _sim: &Sim) -> Vec<String> {
        Vec::new()
    }

    /// What is heard all the time, given the level's own `[sound]`: another piece of music, or more
    /// of it. Raise `intensity` (0..1) as it gets tense, and more of its parts play.
    fn ambience(&self, _sim: &Sim, level: Ambience) -> Ambience {
        level
    }

    /// Prompts along the bottom of the screen: `(action, what it does)`. The engine draws each
    /// action as the device the player used last shows it (a DualSense's ✕, Xbox's A, a key, a
    /// mouse button; nothing on a touch screen, whose controls are on screen). Actions are
    /// `pav_ui::controls`'s words: `move`, `jump`, `interact`, `confirm`, `back`, `menu`...
    fn prompts(&self, _sim: &Sim) -> Vec<(&'static str, String)> {
        Vec::new()
    }

    /// What it shows and takes over besides: its own HUD, menus, camera and mouse
    /// (`screen::Screen`).
    fn screen(&self, _sim: &Sim) -> Screen {
        Screen::default()
    }

    /// What to keep for the player's next visit (the best score, how far they came). The app
    /// stores it a moment after it changes, on 52in1 on every device of theirs, and gives it to
    /// `restore` when the game starts. Ids and numbers, with room for what a newer build adds.
    fn keep(&self) -> Option<serde_json::Value> {
        None
    }

    fn restore(&mut self, _kept: &serde_json::Value) {}

    /// How well it goes, higher is better, and in a few words ("41 shards"): what players of a
    /// round on 52in1 are ranked by, side by side or against each other's ghosts.
    fn score(&self, _sim: &Sim) -> Option<(f64, String)> {
        None
    }

    /// The game's state for tools and tests (`play`), as JSON.
    fn status(&self, _sim: &Sim) -> serde_json::Value {
        serde_json::Value::Null
    }

    fn outcome(&self) -> Outcome {
        Outcome::Playing
    }

    /// The input a good player would give this tick. `play bot=true` and the tests drive the
    /// player with it; teach it every new rule, and keep a test that it wins. (What it works out
    /// and keeps for itself belongs in a `#[serde(skip)]` field.)
    fn bot(&mut self, _sim: &Sim) -> InputFrame {
        InputFrame::default()
    }
}

/// One line of [`GAMES`]: made with [`entry`].
pub struct Entry {
    pub key: &'static str,
    pub about: &'static str,
    /// Builds the scene and sets `sim.state.play`. The `&str` is the rest of the scene name
    /// after `<key>/` (a level number, say), if any.
    pub build: fn(&mut Sim, Option<&str>) -> Result<()>,
    /// Its own sounds and music (`Game::SOUNDS`), and models (`Game::MODELS`).
    pub sounds: &'static str,
    pub models: &'static str,
    /// How many can play in one world (`Game::SEATS`).
    pub seats: u32,
    load: fn(ciborium::Value) -> Result<GameBox, String>,
}

/// A [`GAMES`] line for the game type `G`.
pub const fn entry<G: Game>(about: &'static str, build: fn(&mut Sim, Option<&str>) -> Result<()>) -> Entry {
    Entry { key: G::KEY, about, build, sounds: G::SOUNDS, models: G::MODELS, seats: G::SEATS, load: load_as::<G> }
}

fn load_as<G: Game>(v: ciborium::Value) -> Result<GameBox, String> {
    v.deserialized::<G>().map(GameBox::new).map_err(|e| e.to_string())
}

/// A game's level text: `crates/pav_core/src/games/<key>.toml` read from disk when the program
/// runs anywhere in the repository (`pav`, `cargo run`, tests), so an edit shows at the next
/// `load` with no rebuild; else `built_in`, the copy embedded with `include_str!` (the browser,
/// a shipped executable).
pub fn level_text(key: &str, built_in: &'static str) -> std::borrow::Cow<'static, str> {
    if let Some(text) = tried(key) {
        return text.into();
    }
    match repo_file(&format!("crates/pav_core/src/games/{key}.toml")) {
        Some(text) => text.into(),
        None => built_in.into(),
    }
}

/// The text of a game's own models, by its key: as it is on disk now, or as built in.
fn models_text(key: &str) -> Option<std::borrow::Cow<'static, str>> {
    let game = find(key).filter(|g| !g.models.is_empty())?;
    Some(match repo_file(&format!("crates/pav_core/src/games/{key}.models.json")) {
        Some(text) => text.into(),
        None => game.models.into(),
    })
}

fn models_read(key: &str) -> Option<Result<serde_json::Map<String, serde_json::Value>, String>> {
    let text = models_text(key)?;
    Some(serde_json::from_str(&text).map_err(|e| format!("{key}.models.json: {e}")))
}

/// The names of a game's own models.
pub fn models(key: &str) -> Vec<String> {
    let read = models_read(key).and_then(|m| m.ok()).unwrap_or_default();
    read.into_iter().map(|(name, _)| name).collect()
}

/// One of them as the library reads a prop.
pub(crate) fn model(key: &str, name: &str) -> Option<Result<String, String>> {
    let mut all = match models_read(key)? {
        Ok(all) => all,
        Err(e) => return Some(Err(e)),
    };
    let mut model = all.remove(name)?;
    if let Some(m) = model.as_object_mut() {
        m.entry("name").or_insert_with(|| name.into());
        m.entry("format").or_insert_with(|| 2.into());
        m.entry("unit").or_insert_with(|| "cm".into());
    }
    Some(Ok(model.to_string()))
}

/// A game begins: models that were edited since are read anew.
pub(crate) fn fresh_models(key: &'static str) {
    static READ: std::sync::Mutex<BTreeMap<&str, String>> = std::sync::Mutex::new(BTreeMap::new());
    let Some(text) = models_text(key) else { return };
    let mut read = READ.lock().unwrap();
    if read.get(key).is_none_or(|was| *was != text) {
        read.insert(key, text.into_owned());
        crate::props::forget(key);
    }
}

thread_local! {
    /// A level on trial (`try_level`): its file's name, its text, and whether the game has read it.
    static TRIED: std::cell::RefCell<Option<(String, String, bool)>> = const { std::cell::RefCell::new(None) };
}

fn tried(key: &str) -> Option<String> {
    TRIED.with_borrow_mut(|t| {
        let (_, text, read) = t.as_mut().filter(|t| t.0 == key)?;
        *read = true;
        Some(text.clone())
    })
}

/// What a game says of a level of its own (`<key>.toml`, or `<key>_<more>.toml`) whose text is `text`: it
/// is built with it, its rules' numbers and all, and no file changes. None when no game reads such a file
/// as it starts.
pub fn try_level(file: &str, text: &str) -> Option<Result<()>> {
    let game = of_file(file)?;
    with_level(file, text, || Sim::new(game.key, 1).map(drop))
}

/// The game whose level a file of this name is.
pub fn of_file(file: &str) -> Option<&'static Entry> {
    let of = |key: &str| file.strip_prefix(key).is_some_and(|more| more.is_empty() || more.starts_with('_'));
    GAMES.iter().filter(|g| of(g.key)).max_by_key(|g| g.key.len())
}

/// Does `f` with `text` for what `<file>.toml` says, in this thread and a `sweep`'s. None when nobody read it.
pub fn with_level<T>(file: &str, text: &str, f: impl FnOnce() -> T) -> Option<T> {
    TRIED.set(Some((file.into(), text.into(), false)));
    let out = f();
    TRIED.take().is_some_and(|t| t.2).then_some(out)
}

/// What is wrong with a game's own models, each by its name.
pub fn check_models(key: &str) -> Vec<String> {
    let Some(read) = models_read(key) else { return Vec::new() };
    let names = match read {
        Ok(all) => all.into_iter().map(|(name, _)| format!("GAME/{key}/{name}")),
        Err(e) => return vec![e],
    };
    names.filter_map(|name| crate::props::resolve_parts(&name, 0).err().map(|e| format!("{name}: {e}"))).collect()
}

/// A file of the repository as it is on disk now, when the program runs in it (from the root or
/// any folder below). None in the browser and for a shipped executable.
pub fn repo_file(path: &str) -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let here = std::env::current_dir().ok()?;
        let root = here.ancestors().find(|d| d.join("crates/pav_core").is_dir())?;
        std::fs::read_to_string(root.join(path)).ok()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        None
    }
}

/// A game as its bot left it.
pub struct Run {
    pub seed: u64,
    pub outcome: Outcome,
    /// Ticks played.
    pub ticks: u64,
    pub sim: Sim,
}

/// Plays `scene` with the game's own bot on every seed, for `ticks` at most, as many at once as there are
/// processors; `begin` may change each world before it starts (more players, another setting). In the order
/// of the seeds. (A browser has one thread.)
pub fn sweep(
    scene: &str,
    seeds: impl IntoIterator<Item = u64>,
    ticks: u64,
    begin: impl Fn(&mut Sim) -> Result<()> + Sync,
) -> Result<Vec<Run>> {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let seeds: Vec<u64> = seeds.into_iter().collect();
    let (next, runs) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    // (A level on trial is on trial in every thread.)
    let trial = TRIED.with_borrow(Clone::clone);
    let read = std::sync::atomic::AtomicBool::new(false);
    let play = || {
        TRIED.set(trial.clone());
        while let Some(&seed) = seeds.get(next.fetch_add(1, Ordering::Relaxed)) {
            let run = Sim::new(scene, seed).and_then(|mut sim| {
                begin(&mut sim)?;
                let (outcome, ticks) = sim.run_bot(ticks);
                Ok(Run { seed, outcome, ticks, sim })
            });
            runs.lock().unwrap().push((seed, run));
        }
        read.fetch_or(TRIED.with_borrow(|t| t.as_ref().is_some_and(|t| t.2)), Ordering::Relaxed);
    };
    #[cfg(target_arch = "wasm32")]
    play();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let hands = std::thread::available_parallelism().map_or(1, |n| n.get()).min(seeds.len().max(1));
        std::thread::scope(|s| (0..hands).for_each(|_| drop(s.spawn(play))));
    }
    TRIED.with_borrow_mut(|t| t.iter_mut().for_each(|t| t.2 |= read.load(Ordering::Relaxed)));
    let mut runs = runs.into_inner().unwrap();
    runs.sort_by_key(|r| r.0);
    runs.into_iter().map(|r| r.1).collect()
}

/// The game registered under `key`.
pub fn find(key: &str) -> Option<&'static Entry> {
    GAMES.iter().find(|g| g.key == key)
}

/// A running game in `SimState::play`: clones (rewind, snapshots) and serializes (snapshot
/// files, the state hash) through the game's own derives.
pub struct GameBox(Box<dyn DynGame>);

impl GameBox {
    pub fn new<G: Game>(game: G) -> Self {
        Self(Box::new(game))
    }

    pub fn key(&self) -> &'static str {
        self.0.key()
    }

    /// How many can play in one world (`Game::SEATS`).
    pub fn seats(&self) -> u32 {
        self.0.seats()
    }
    pub(crate) fn join(&mut self, sim: &mut Sim, seat: u32) -> Option<EntityId> {
        self.0.join(sim, seat)
    }
    pub(crate) fn leave(&mut self, sim: &mut Sim, seat: u32, id: EntityId) {
        self.0.leave(sim, seat, id)
    }

    /// The game as its own type (None for another game).
    pub fn get<G: Game>(&self) -> Option<&G> {
        self.0.as_any().downcast_ref()
    }

    pub fn get_mut<G: Game>(&mut self) -> Option<&mut G> {
        self.0.as_any_mut().downcast_mut()
    }

    pub fn hud(&self, sim: &Sim) -> Vec<String> {
        self.0.hud(sim)
    }
    pub fn prompts(&self, sim: &Sim) -> Vec<(&'static str, String)> {
        self.0.prompts(sim)
    }

    pub fn status(&self, sim: &Sim) -> serde_json::Value {
        self.0.status(sim)
    }

    pub fn outcome(&self) -> Outcome {
        self.0.outcome()
    }

    pub fn screen(&self, sim: &Sim) -> Screen {
        self.0.screen(sim)
    }
    pub fn ambience(&self, sim: &Sim, level: Ambience) -> Ambience {
        self.0.ambience(sim, level)
    }
    pub fn keep(&self) -> Option<serde_json::Value> {
        self.0.keep()
    }
    pub fn restore(&mut self, kept: &serde_json::Value) {
        self.0.restore(kept)
    }
    pub fn score(&self, sim: &Sim) -> Option<(f64, String)> {
        self.0.score(sim)
    }
}

impl Clone for GameBox {
    fn clone(&self) -> Self {
        Self(self.0.clone_box())
    }
}

#[derive(Serialize, Deserialize)]
struct Saved {
    key: String,
    state: ciborium::Value,
}

impl Serialize for GameBox {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let state = self.0.save().map_err(serde::ser::Error::custom)?;
        Saved { key: self.key().to_string(), state }.serialize(s)
    }
}

impl<'de> Deserialize<'de> for GameBox {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let saved = Saved::deserialize(d)?;
        let Some(entry) = find(&saved.key) else {
            let known: Vec<&str> = GAMES.iter().map(|g| g.key).collect();
            return Err(D::Error::custom(format!("unknown game '{}' (known: {})", saved.key, known.join(", "))));
        };
        (entry.load)(saved.state).map_err(D::Error::custom)
    }
}

/// [`Game`] as an object (the trait itself isn't one: `Clone` and serde).
trait DynGame: Send + Sync {
    fn key(&self) -> &'static str;
    fn seats(&self) -> u32;
    fn join(&mut self, sim: &mut Sim, seat: u32) -> Option<EntityId>;
    fn leave(&mut self, sim: &mut Sim, seat: u32, id: EntityId);
    fn clone_box(&self) -> Box<dyn DynGame>;
    fn save(&self) -> Result<ciborium::Value, String>;
    fn pre(&mut self, sim: &mut Sim, input: &InputFrame, dt: f32, events: &mut Vec<SimEvent>) -> BTreeMap<EntityId, InputFrame>;
    fn post(&mut self, sim: &mut Sim, dt: f32, events: &mut Vec<SimEvent>);
    fn hud(&self, sim: &Sim) -> Vec<String>;
    fn prompts(&self, sim: &Sim) -> Vec<(&'static str, String)>;
    fn status(&self, sim: &Sim) -> serde_json::Value;
    fn outcome(&self) -> Outcome;
    fn bot(&mut self, sim: &Sim) -> InputFrame;
    fn screen(&self, sim: &Sim) -> Screen;
    fn ambience(&self, sim: &Sim, level: Ambience) -> Ambience;
    fn keep(&self) -> Option<serde_json::Value>;
    fn restore(&mut self, kept: &serde_json::Value);
    fn score(&self, sim: &Sim) -> Option<(f64, String)>;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<G: Game> DynGame for G {
    fn key(&self) -> &'static str {
        G::KEY
    }
    fn seats(&self) -> u32 {
        G::SEATS
    }
    fn join(&mut self, sim: &mut Sim, seat: u32) -> Option<EntityId> {
        Game::join(self, sim, seat)
    }
    fn leave(&mut self, sim: &mut Sim, seat: u32, id: EntityId) {
        Game::leave(self, sim, seat, id)
    }
    fn clone_box(&self) -> Box<dyn DynGame> {
        Box::new(self.clone())
    }
    fn save(&self) -> Result<ciborium::Value, String> {
        ciborium::Value::serialized(self).map_err(|e| e.to_string())
    }
    fn pre(&mut self, sim: &mut Sim, input: &InputFrame, dt: f32, events: &mut Vec<SimEvent>) -> BTreeMap<EntityId, InputFrame> {
        Game::pre(self, sim, input, dt, events)
    }
    fn post(&mut self, sim: &mut Sim, dt: f32, events: &mut Vec<SimEvent>) {
        Game::post(self, sim, dt, events)
    }
    fn hud(&self, sim: &Sim) -> Vec<String> {
        Game::hud(self, sim)
    }
    fn prompts(&self, sim: &Sim) -> Vec<(&'static str, String)> {
        Game::prompts(self, sim)
    }
    fn status(&self, sim: &Sim) -> serde_json::Value {
        Game::status(self, sim)
    }
    fn outcome(&self) -> Outcome {
        Game::outcome(self)
    }
    fn bot(&mut self, sim: &Sim) -> InputFrame {
        Game::bot(self, sim)
    }
    fn ambience(&self, sim: &Sim, level: Ambience) -> Ambience {
        Game::ambience(self, sim, level)
    }
    fn screen(&self, sim: &Sim) -> Screen {
        Game::screen(self, sim)
    }
    fn keep(&self) -> Option<serde_json::Value> {
        Game::keep(self)
    }
    fn restore(&mut self, kept: &serde_json::Value) {
        Game::restore(self, kept)
    }
    fn score(&self, sim: &Sim) -> Option<(f64, String)> {
        Game::score(self, sim)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Sim {
    /// The running game from [`GAMES`], if this scene is one.
    pub fn play(&self) -> Option<&GameBox> {
        self.state.play.as_ref()
    }

    /// The running game's outcome (`Playing` when there is none).
    pub fn outcome(&self) -> Outcome {
        self.play().map(|g| g.outcome()).unwrap_or_default()
    }

    /// The running game's bot input (none without a game).
    pub fn bot_input(&mut self) -> InputFrame {
        let Some(mut g) = self.state.play.take() else { return InputFrame::default() };
        let input = g.0.bot(self);
        self.state.play = Some(g);
        input
    }

    pub(crate) fn play_pre(&mut self, input: &InputFrame, dt: f32, events: &mut Vec<SimEvent>) -> BTreeMap<EntityId, InputFrame> {
        let Some(mut g) = self.state.play.take() else { return BTreeMap::new() };
        let out = g.0.pre(self, input, dt, events);
        self.state.play = Some(g);
        out
    }

    pub(crate) fn play_post(&mut self, dt: f32, events: &mut Vec<SimEvent>) {
        let Some(mut g) = self.state.play.take() else { return };
        g.0.post(self, dt, events);
        self.state.play = Some(g);
    }

    pub(crate) fn play_hud(&self) -> Vec<String> {
        self.play().map(|g| g.hud(self)).unwrap_or_default()
    }

    pub(crate) fn play_prompts(&self) -> Vec<(String, String)> {
        self.play().map(|g| g.prompts(self).into_iter().map(|(a, w)| (a.to_string(), w)).collect()).unwrap_or_default()
    }

    /// Asks for the running game to be built anew at the end of this tick: from its start
    /// (None), or as the scene `<key>/<rest>`, its next level. What it keeps (`Game::keep`) goes
    /// with it, and so does everyone who plays. For a game's `pre` and `post`.
    pub fn play_scene(&mut self, rest: Option<&str>) {
        self.state.play_next = Some(rest.unwrap_or_default().to_string());
    }

    pub(crate) fn play_travel(&mut self, events: &mut Vec<SimEvent>) {
        let Some(rest) = self.state.play_next.take() else { return };
        let Some((key, kept)) = self.play().map(|g| (g.key(), g.keep())) else { return };
        let scene = if rest.is_empty() { key.to_string() } else { format!("{key}/{rest}") };
        let mut fresh = self.elsewhere();
        if let Err(e) = crate::scenes::build(&mut fresh, &scene) {
            log::error!("{scene}: {e:#}");
            self.say(format!("{scene}: {e:#}"));
            return;
        }
        if let (Some(g), Some(kept)) = (&mut fresh.state.play, kept) {
            g.restore(&kept);
        }
        fresh.bring_players(&self.state.players);
        self.arrive(fresh, scene);
        events.push(SimEvent::Travel { place: u32::MAX });
    }

    /// The running game's own screen and score, for the frame.
    pub(crate) fn play_screen(&self) -> (Option<std::sync::Arc<Screen>>, Option<(f64, String)>) {
        let Some(g) = self.play() else { return (None, None) };
        let mut s = g.screen(self);
        s.points |= !self.walks();
        for p in &self.state.pops {
            p.show(&mut s, (self.state.tick - p.tick) as f32 * self.dt());
        }
        ((s != Screen::default()).then(|| s.into()), g.score(self))
    }

    /// Plays the running game with its bot until it is won or lost, or `ticks` pass.
    /// Returns the outcome and the ticks played.
    pub fn run_bot(&mut self, ticks: u64) -> (Outcome, u64) {
        for t in 0..ticks {
            let o = self.outcome();
            if o != Outcome::Playing {
                return (o, t);
            }
            // (Everyone who plays, by the bot.)
            let inputs = self.bots();
            self.step_all(&inputs);
        }
        (self.outcome(), ticks)
    }
}
