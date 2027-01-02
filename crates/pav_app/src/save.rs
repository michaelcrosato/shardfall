//! What is kept of a player: the hero (level, gear, bags, stash, passives, potions, waypoints)
//! with the heroes of the other playable characters waiting in the Hall of Heroes, and the best
//! runs in the trials, each a JSON value of its own: files next to the executable, or the
//! browser's local storage, where 52in1 carries them from device to device (AI Hub Saves v1,
//! docs/AI_HUB.md). The hero is written after every step forward and as the page is hidden, never
//! before play begins (`Keeper`), and read whenever a game scene starts. A save this build can't
//! read stays as it is until the player agrees to replace it. What the storage won't take (it is full, or
//! closed to the game) is kept here and stays what the player has, in any scene, until it goes through.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use pav_core::arpg::GameFrame;
use pav_core::arpg::hero::Hero;

/// One more each time what a save holds changes; an older one is still read.
const VERSION: u32 = 1;

#[derive(serde::Serialize, serde::Deserialize)]
struct SaveFile {
    version: u32,
    hero: Hero,
    /// The other characters' heroes, by character (saves before there were characters have none).
    #[serde(default)]
    roster: BTreeMap<String, Hero>,
}

/// The best results.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Best {
    pub version: u32,
    /// The most trials cleared in one run.
    pub run: u32,
}

/// Text kept under a name: a file beside the executable, or an item of the browser's storage.
#[derive(Clone)]
struct Slot(Cow<'static, str>);

const fn slot(name: &'static str) -> Slot {
    Slot(Cow::Borrowed(name))
}

/// What the storage didn't take, by name, until it does.
static WAITING: Mutex<BTreeMap<Cow<'static, str>, String>> = Mutex::new(BTreeMap::new());

const HERO: Slot = slot("shardfall_save");
const BEST: Slot = slot("shardfall_best");
const PREFS: Slot = slot("shardfall_prefs");

impl Slot {
    fn waiting(&self) -> Option<String> {
        WAITING.lock().unwrap().get(&self.0).cloned()
    }

    /// What was put here last, whether the storage took it or not.
    fn get(&self) -> Option<String> {
        self.waiting().or_else(|| self.read())
    }

    /// Keeps `text`; whether the storage took it.
    fn put(&self, text: &str) -> bool {
        let kept = self.write(text);
        let mut waiting = WAITING.lock().unwrap();
        if kept {
            waiting.remove(&self.0);
        } else if waiting.insert(self.0.clone(), text.into()).is_none() {
            log::warn!("{} could not be saved: it is tried again", self.0);
        }
        kept
    }

    /// Where a record goes, and is read from: here, or the first place beside it (`_2`, `_3`) that is free or has one that
    /// reads. What can't be read is left as it is: nobody was asked whether that may go.
    fn readable(&self, reads: impl Fn(&str) -> bool) -> Slot {
        let at = |n: u32| if n == 1 { self.clone() } else { Slot(format!("{}_{n}", self.0).into()) };
        (1..9).map(at).find(|s| s.get().is_none_or(|t| reads(&t))).unwrap_or_else(|| at(9))
    }

    #[cfg(all(not(target_arch = "wasm32"), not(test)))]
    fn path(&self) -> std::path::PathBuf {
        crate::boot::exe_dir().join(format!("{}.json", self.0))
    }

    #[cfg(all(not(target_arch = "wasm32"), not(test)))]
    fn read(&self) -> Option<String> {
        std::fs::read_to_string(self.path()).ok()
    }

    /// Whole or not at all: a temporary file renamed over the old one.
    #[cfg(all(not(target_arch = "wasm32"), not(test)))]
    fn write(&self, text: &str) -> bool {
        let p = self.path();
        let tmp = p.with_extension("json.tmp");
        std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &p)).is_ok()
    }

    #[cfg(target_arch = "wasm32")]
    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    #[cfg(target_arch = "wasm32")]
    fn read(&self) -> Option<String> {
        Self::storage()?.get_item(&self.0).ok()?
    }

    #[cfg(target_arch = "wasm32")]
    fn write(&self, text: &str) -> bool {
        Self::storage().and_then(|s| s.set_item(&self.0, text).ok()).is_some()
    }

    #[cfg(test)]
    fn read(&self) -> Option<String> {
        tests::SHELF.with_borrow(|s| s.items.get(&*self.0).cloned())
    }

    #[cfg(test)]
    fn write(&self, text: &str) -> bool {
        tests::SHELF.with_borrow_mut(|s| {
            s.tries += 1;
            !s.full && s.items.insert(self.0.to_string(), text.into()).is_none_or(|_| true)
        })
    }
}

/// The hero as the storage has it.
#[derive(Default)]
struct Stored {
    text: Option<String>,
    /// Something is there that this build can't read: nothing is written over it.
    unreadable: bool,
}

static STORED: Mutex<Stored> = Mutex::new(Stored { text: None, unreadable: false });

/// What there is to go on with.
pub enum Saved {
    Nothing,
    Hero(Box<Hero>, BTreeMap<String, Hero>),
    /// A newer build's, or damaged.
    Unreadable,
}

fn parse(text: &str) -> Result<(Hero, BTreeMap<String, Hero>), String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if let Some(n) = v["version"].as_u64().filter(|n| *n > VERSION as u64) {
        return Err(format!("version {n} (this build reads up to {VERSION})"));
    }
    whole(&v["hero"])?;
    for (who, h) in v["roster"].as_object().into_iter().flatten() {
        whole(h).map_err(|e| format!("{who}: {e}"))?;
    }
    serde_json::from_value::<SaveFile>(v).map(|f| (f.hero, f.roster)).map_err(|e| e.to_string())
}

/// Whether this is a hero, and not what is left of one: a field that isn't there is filled in (an older build had fewer),
/// so a hero of whom nothing is left would come out as one who begins. These every build has written.
fn whole(h: &serde_json::Value) -> Result<(), String> {
    let number = |k: &str| h[k].as_f64().filter(|v| v.is_finite() && *v >= 0.0);
    if !number("level").is_some_and(|l| (1.0..100_000.0).contains(&l)) {
        return Err("a hero without a level".into());
    }
    match ["xp", "gold"].into_iter().find(|k| number(k).is_none()) {
        Some(k) => Err(format!("a hero without {k}")),
        None => match ["bar", "equipment", "inventory"].into_iter().find(|k| !h[*k].is_array()) {
            Some(k) => Err(format!("a hero without {k}")),
            None => Ok(()),
        },
    }
}

/// The saved hero and the others waiting in the hall.
pub fn load() -> Saved {
    let (waiting, text) = (HERO.waiting(), HERO.read());
    let mut stored = STORED.lock().unwrap();
    stored.unreadable = false;
    stored.text = text;
    match waiting.as_deref().or(stored.text.as_deref()).map(parse) {
        None => Saved::Nothing,
        Some(Ok((hero, roster))) => Saved::Hero(Box::new(hero), roster),
        Some(Err(e)) => {
            log::warn!("the save was left as it is: {e}");
            stored.unreadable = true;
            Saved::Unreadable
        }
    }
}

/// A save is there that this build can't read (as `load` found).
pub fn unreadable() -> bool {
    STORED.lock().unwrap().unreadable
}

/// The hero isn't saved: the storage is full, or closed to the game. It is tried again.
pub fn failing() -> bool {
    HERO.waiting().is_some()
}

/// Something isn't saved: `save_from` tries it again, whatever is being played by now.
pub fn behind() -> bool {
    !WAITING.lock().unwrap().is_empty()
}

fn retry() {
    let waiting = WAITING.lock().unwrap().clone();
    for (name, text) in waiting {
        let hero = name == HERO.0;
        if Slot(name).put(&text) && hero {
            STORED.lock().unwrap().text = Some(text);
        }
    }
}

/// Writes the hero and the others waiting in the hall; true when they are kept.
pub fn write(hero: &Hero, roster: &BTreeMap<String, Hero>) -> bool {
    let f = SaveFile { version: VERSION, hero: hero.clone(), roster: roster.clone() };
    let Ok(text) = serde_json::to_string(&f) else { return false };
    let mut stored = STORED.lock().unwrap();
    if stored.unreadable {
        return false;
    }
    if stored.text.as_ref() == Some(&text) {
        WAITING.lock().unwrap().remove(&HERO.0);
        return true;
    }
    let kept = HERO.put(&text);
    if kept {
        stored.text = Some(text);
    }
    kept
}

/// The player starts anew, over whatever is there: the next save takes its place.
pub fn replace() {
    let mut stored = STORED.lock().unwrap();
    stored.unreadable = false;
    stored.text = None;
    WAITING.lock().unwrap().remove(&HERO.0);
}

/// The page is Shardfall's, and a game of `pav_core::games` is opened in its pavilion.
static VISITED: AtomicBool = AtomicBool::new(false);

/// What opens with this scene: a game of the hook's own page, or Shardfall's.
pub fn page_of(scene: &str) {
    let key = scene.split('/').next().unwrap_or_default();
    VISITED.store(pav_core::games::find(key).is_none(), Ordering::Relaxed);
}

/// Where a game of `pav_core::games` keeps its own (`Game::keep`): `<key>_save`; opened in Shardfall among Shardfall's,
/// for 52in1 carries the saves a page names, and each begins with its own game's name.
fn kept(key: &str) -> Slot {
    let of = if VISITED.load(Ordering::Relaxed) { "shardfall_" } else { "" };
    Slot(format!("{of}{key}_save").into())
}

/// Saves the running game's hero, where it is the player's own, a run's best, or what a `games`
/// game keeps; and what there was no room for before.
pub fn save_from(sim: &pav_core::Sim) {
    retry();
    if let Some((key, Some(v))) = sim.play().map(|g| (g.key(), g.keep())) {
        let (text, mut last) = (v.to_string(), LAST.lock().unwrap());
        if last.0 != key {
            *last = (key.to_string(), String::new(), kept(key).readable(is_object));
        }
        if last.1 != text {
            last.2.put(&text);
            last.1 = text;
        }
    }
    let Some(g) = &sim.state.game else { return };
    if let Some(run) = g.run.as_ref().filter(|r| r.beaten) {
        keep_best(run.best);
    }
    if g.keeps_hero() {
        write(&g.hero_kept(), &g.roster);
    }
}

/// What a `games` game kept last, by its key, and where: nothing is written until that is another.
static LAST: Mutex<(String, String, Slot)> = Mutex::new((String::new(), String::new(), Slot(std::borrow::Cow::Borrowed(""))));

/// Whether a game can make something of what was kept (by this build, another, or nobody knows who): it comes back with
/// it, every part as what it was.
fn makes_sense(g: &pav_core::games::GameBox, text: &str) -> bool {
    use serde_json::Value;
    let Ok(Value::Object(was)) = serde_json::from_str(text) else { return false };
    let mut tried = g.clone();
    let fresh = tried.keep();
    let was = Value::Object(was);
    tried.restore(&was);
    let (Some(was), now) = (was.as_object(), tried.keep()) else { return false };
    if was.is_empty() || fresh.as_ref().and_then(Value::as_object) == Some(was) {
        return true;
    }
    let alike = |a: &Value, b: &Value| a.is_null() || b.is_null() || std::mem::discriminant(a) == std::mem::discriminant(b);
    now != fresh
        && now.as_ref().and_then(Value::as_object).is_some_and(|n| n.iter().all(|(k, v)| was.get(k).is_none_or(|w| alike(v, w))))
}

/// Puts what was saved into a freshly built game scene: the player's hero, a run's best.
pub fn restore_into(sim: &mut pav_core::Sim) -> Option<u32> {
    if let Some(g) = &mut sim.state.play {
        // (Before 2027-01-01 both had the one name: what is there goes over to its own with the next save.)
        let slot = kept(g.key()).readable(|t| makes_sense(g, t));
        let text = slot.get();
        let old = text.is_none();
        let text = text.or_else(|| Slot(format!("{}_save", g.key()).into()).get());
        if let Some(v) = text.as_ref().and_then(|t| serde_json::from_str(t).ok()) {
            g.restore(&v);
        }
        // (Opened and left alone, the save stays as it was.)
        let now = g.keep().filter(|_| !(old && text.is_some()));
        *LAST.lock().unwrap() = (g.key().to_string(), now.map_or(String::new(), |v| v.to_string()), slot);
    }
    let g = sim.state.game.as_mut()?;
    if let Some(run) = &mut g.run {
        run.best = best().run;
    }
    if !g.keeps_hero() {
        return None;
    }
    let Saved::Hero(hero, roster) = load() else { return None };
    let level = hero.level;
    sim.load_hero(*hero).then(|| sim.load_roster(roster)).map(|_| level)
}

pub fn best() -> Best {
    BEST.readable(is_best).get().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn is_best(text: &str) -> bool {
    serde_json::from_str::<Best>(text).is_ok()
}

fn is_object(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text).is_ok_and(|v| v.is_object())
}

/// Keeps a run's best (never a lower one over it, nor anything over a newer build's).
fn keep_best(run: u32) {
    let old = best();
    if run > old.run && old.version <= VERSION {
        BEST.readable(is_best).put(&serde_json::to_string(&Best { version: VERSION, run }).unwrap_or_default());
    }
}

/// Decides when the hero is written while playing: at every step forward (a level, a find, a purchase,
/// a skill or passive, another place), at once (a burst of them twenty times a second: a full save takes a
/// millisecond), and every ten seconds while anything else changes (gold, kills, experience) or the
/// last save didn't go through.
#[derive(Default)]
pub struct Keeper {
    seen: Option<Seen>,
    waiting: bool,
    last: f64,
    run: u32,
}

#[derive(PartialEq)]
struct Seen {
    step: (u32, u64, u32),
    rest: (u64, u64, u64, u32),
}

impl Keeper {
    /// Called every frame of a game, `now` in seconds: whether to save.
    pub fn due(&mut self, g: &GameFrame, now: f64) -> bool {
        if let Some(run) = g.trial.as_ref().and_then(|t| t.run) {
            if run.beaten && run.best > self.run {
                keep_best(run.best);
                self.run = run.best;
            }
            return false;
        }
        let Some(h) = &g.hero else { return false };
        let new = Seen {
            step: (h.level, g.inv.as_ref().map_or(0, |i| i.rev), g.place.code()),
            rest: (h.gold, h.kills, h.xp.to_bits(), h.potions),
        };
        let Some(seen) = &mut self.seen else {
            // The first look at a hero: nothing was played yet.
            (self.seen, self.last) = (Some(new), now);
            return false;
        };
        if seen.step != new.step {
            (seen.step, self.waiting) = (new.step, true);
        }
        let since = now - self.last;
        let due = (self.waiting && since >= 0.05) || ((seen.rest != new.rest || failing()) && since >= 10.0);
        if due {
            (seen.rest, self.waiting, self.last) = (new.rest, false, now);
        }
        due
    }
}

/// The browser takes a page away without a word to the game: what happened since the last save
/// is written in the event itself.
#[cfg(target_arch = "wasm32")]
pub fn save_as_hidden(sim: std::rc::Rc<std::cell::RefCell<pav_core::Sim>>) {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::Closure;
    let Some(window) = web_sys::window() else { return };
    let Some(document) = window.document() else { return };
    let page = document.clone();
    let hidden = Closure::<dyn Fn(web_sys::Event)>::new(move |e: web_sys::Event| {
        if (e.type_() == "pagehide" || page.hidden())
            && let Ok(sim) = sim.try_borrow()
        {
            save_from(&sim);
        }
    });
    let f = hidden.as_ref().unchecked_ref();
    let _ = document.add_event_listener_with_callback("visibilitychange", f);
    let _ = window.add_event_listener_with_callback("pagehide", f);
    hidden.forget();
}

/// Preferences that outlive a session: the touch controls and the graphics quality.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// Touch screens: the first skill strikes the nearest foe by itself.
    pub auto_attack: bool,
    pub quality: crate::quality::Quality,
    /// The player has steered and used a skill by touch: the hints don't come back.
    pub tips_seen: bool,
    /// The language chosen in the Language menu (native builds; the browser keeps it under
    /// `lang:` and the page's path, as AI Hub Languages v1 asks).
    pub lang: Option<String>,
    /// Controller prompts: PlayStation's symbols (the default) or Xbox's letters.
    pub pad_style: pav_ui::glyph::PadStyle,
    /// The controller rumbles (52in1 scales it by the player's own vibration setting too).
    pub vibration: bool,
    /// The picture shakes at heavy blows.
    pub shake: bool,
    /// The game's own volumes, 0 to 1 (52in1's multiply them): effects and music.
    pub effects: f32,
    pub music: f32,
    /// How big menus and the HUD are, on top of the screen's own scale: 0.85, 1 or 1.2.
    pub ui_size: f32,
    /// A DualSense in 52in1: the game's own Motion aim (turning the controller turns the aim).
    /// None until the player picks: on when their 52in1 Motion aim is (`motion::chosen`).
    pub motion_aim: Option<bool>,
    pub motion_sensitivity: crate::motion::Sensitivity,
    /// A DualSense in 52in1: short cues from the controller's speaker, where 52in1 allows it.
    pub pad_speaker: bool,
    /// In 52in1: Shout to roar (a shout into the microphone casts War Cry). None until the
    /// player picks: on once 52in1 allows games the microphone (`voice::on`).
    pub shout_roar: Option<bool>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            auto_attack: true,
            quality: Default::default(),
            tips_seen: false,
            lang: None,
            pad_style: Default::default(),
            vibration: true,
            shake: true,
            effects: 1.0,
            music: 1.0,
            ui_size: 1.0,
            motion_aim: None,
            motion_sensitivity: Default::default(),
            pad_speaker: true,
            shout_roar: None,
        }
    }
}

pub fn load_prefs() -> Prefs {
    PREFS.read().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save_prefs(p: &Prefs) {
    if !serde_json::to_string(p).is_ok_and(|text| PREFS.write(&text)) {
        log::warn!("could not save the preferences");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The storage of the thread a test runs on.
    #[derive(Default)]
    pub struct Shelf {
        pub items: BTreeMap<String, String>,
        pub full: bool,
        pub tries: u32,
    }

    thread_local! {
        pub static SHELF: std::cell::RefCell<Shelf> = Default::default();
    }

    /// The storage is one for the program: one test at a time, from nothing.
    fn alone() -> std::sync::MutexGuard<'static, ()> {
        static ONE: Mutex<()> = Mutex::new(());
        let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        WAITING.lock().unwrap().clear();
        *STORED.lock().unwrap() = Stored::default();
        SHELF.with_borrow_mut(|s| *s = Shelf::default());
        one
    }

    fn full(v: bool) {
        SHELF.with_borrow_mut(|s| s.full = v);
    }

    /// What a game opened in the pavilion keeps is among what 52in1 carries for Shardfall; on a page of its own it has
    /// its own name.
    #[test]
    fn the_hub_carries_the_best_of_a_game_opened_in_the_pavilion() {
        let _one = alone();
        let hub: serde_json::Value = serde_json::from_str(include_str!("../../../web/hub.json")).unwrap();
        let carried: Vec<&str> = hub["saves"].as_array().unwrap().iter().filter_map(|s| s.as_str()).collect();
        assert!(carried.contains(&"shardfall_save") && carried.contains(&"shardfall_best*") && !carried.contains(&&*PREFS.0));
        page_of("world");
        for g in pav_core::games::GAMES {
            let name = format!("{}*", kept(g.key).0);
            assert!(carried.contains(&&*name), "web/hub.json: saves: {name}");
        }
        // One it kept under its old name is still known.
        Slot("starter_save".into()).put(r#"{"best":7.5}"#);
        let mut sim = pav_core::Sim::new("starter", 1).unwrap();
        restore_into(&mut sim);
        assert_eq!(sim.play().unwrap().keep().unwrap()["best"], 7.5);
        save_from(&sim);
        assert!(kept("starter").get().is_some_and(|t| t.contains("7.5")), "and is carried from now on");
        page_of("starter");
        assert_eq!(kept("starter").0, "starter_save");
    }

    fn saved_level() -> Option<u32> {
        match load() {
            Saved::Hero(h, _) => Some(h.level),
            _ => None,
        }
    }

    #[test]
    fn a_save_that_fails_is_tried_again_until_it_goes_through() {
        use pav_core::arpg::HeroHud;
        let _one = alone();
        let mut sim = pav_core::Sim::new("town", 1).unwrap();
        let mut k = Keeper::default();
        let play = |sim: &mut pav_core::Sim, k: &mut Keeper, from: u32, to: u32| {
            for t in from..to {
                let h = &sim.state.game.as_ref().unwrap().hero;
                let hud = HeroHud { level: h.level, gold: h.gold, ..Default::default() };
                if k.due(&GameFrame { hero: Some(hud), ..Default::default() }, t as f64) {
                    save_from(sim);
                }
            }
        };
        play(&mut sim, &mut k, 0, 5);
        full(true);
        sim.state.game.as_mut().unwrap().hero.level = 5;
        play(&mut sim, &mut k, 5, 30);
        assert!(failing() && HERO.read().is_none(), "it says so");
        full(false);
        play(&mut sim, &mut k, 30, 60);
        assert!(!failing());
        assert_eq!(saved_level(), Some(5), "and nothing was lost");
        let tries = SHELF.with_borrow(|s| s.tries);
        play(&mut sim, &mut k, 60, 90);
        assert_eq!(SHELF.with_borrow(|s| s.tries), tries, "nothing changed, nothing written");
    }

    /// What can't be read is left alone; what there is to keep from then on is kept beside it.
    #[test]
    fn a_broken_record_is_not_written_over() {
        let _one = alone();
        BEST.put("x");
        assert_eq!(best(), Best::default(), "nothing to go on with, no error");
        keep_best(0);
        assert_eq!(BEST.get().as_deref(), Some("x"), "nothing to keep yet");
        keep_best(4);
        assert_eq!((best().run, BEST.get().as_deref()), (4, Some("x")));
        BEST.put(r#"{"version":1,"run":"many"}"#);
        keep_best(6);
        assert_eq!((best().run, BEST.get().as_deref()), (6, Some(r#"{"version":1,"run":"many"}"#)), "nor one that says nonsense");
        // A game on the hook alike: opened and left alone, what is there stays.
        kept("starter").put("x");
        let mut sim = pav_core::Sim::new("starter", 1).unwrap();
        restore_into(&mut sim);
        save_from(&sim);
        assert_eq!(kept("starter").get().as_deref(), Some("x"));
        sim.run_bot(3600);
        save_from(&sim);
        assert_eq!(kept("starter").get().as_deref(), Some("x"));
        let mut again = pav_core::Sim::new("starter", 1).unwrap();
        restore_into(&mut again);
        assert_eq!(again.play().unwrap().keep(), sim.play().unwrap().keep(), "a best time to keep");
        // One beside it that can't be read either (a newer build's) is as safe; and so is one a game can make nothing of.
        BEST.put("x");
        slot("shardfall_best_2").put(r#"{"version":99,"run":"new format"}"#);
        keep_best(9);
        assert_eq!((best().run, slot("shardfall_best_2").get().as_deref()), (9, Some(r#"{"version":99,"run":"new format"}"#)));
        for odd in [r#"{"best":"7.50"}"#, r#"{"coins":3}"#, "[1]"] {
            SHELF.with_borrow_mut(|s| s.items.clear());
            kept("starter").put(odd);
            let mut sim = pav_core::Sim::new("starter", 1).unwrap();
            restore_into(&mut sim);
            sim.run_bot(3600);
            save_from(&sim);
            assert_eq!(kept("starter").get().as_deref(), Some(odd));
            let mut again = pav_core::Sim::new("starter", 1).unwrap();
            restore_into(&mut again);
            assert_eq!(again.play().unwrap().keep(), sim.play().unwrap().keep());
        }
    }

    /// No room on the device: the hero goes from place to place as they are, not as they were last saved, and
    /// is saved as soon as there is room, from wherever the player is then.
    #[test]
    fn what_could_not_be_saved_is_still_what_the_player_has() {
        let _one = alone();
        let hero = |sim: &pav_core::Sim| sim.state.game.as_ref().unwrap().hero.clone();
        let mut sim = pav_core::Sim::new("town", 1).unwrap();
        sim.state.game.as_mut().unwrap().hero.gold = 100;
        save_from(&sim);
        full(true);
        sim.state.game.as_mut().unwrap().hero.gold = 300;
        save_from(&sim);
        assert!(failing() && behind());
        // Another scene, as the app loads it.
        let mut next = pav_core::Sim::new("level/1", 1).unwrap();
        restore_into(&mut next);
        assert_eq!(hero(&next).gold, 300);
        save_from(&next);
        assert!(failing(), "and it still says so");
        // To a trial, with a hero of its own; the player's is saved from there.
        let trial = pav_core::Sim::new("trial/pack", 1).unwrap();
        full(false);
        save_from(&trial);
        assert!(!failing() && !behind());
        let mut town = pav_core::Sim::new("town", 1).unwrap();
        restore_into(&mut town);
        assert_eq!(hero(&town).gold, 300);
        // So with what a game of the hook keeps.
        full(true);
        kept("starter").put("7");
        assert_eq!((kept("starter").get().as_deref(), kept("starter").read()), (Some("7"), None));
        full(false);
        save_from(&trial);
        assert_eq!(kept("starter").read().as_deref(), Some("7"));
    }

    #[test]
    fn a_runs_best_is_kept_as_the_page_goes_and_after_a_failure() {
        let _one = alone();
        let mut sim = pav_core::Sim::new("trials", 1).unwrap();
        let g = sim.state.game.as_mut().unwrap();
        let run = g.run.as_mut().unwrap();
        (run.cleared, run.best, run.beaten) = (4, 4, true);
        save_from(&sim);
        assert_eq!(best().run, 4);
        full(true);
        sim.state.game.as_mut().unwrap().run.as_mut().unwrap().best = 6;
        let frame = sim.frame().game.unwrap();
        Keeper::default().due(&frame, 1.0);
        assert!(behind() && best().run == 6 && !BEST.read().unwrap().contains('6'));
        full(false);
        save_from(&sim);
        assert!(!behind() && BEST.read().unwrap().contains('6'));
    }

    #[test]
    fn a_save_of_any_older_build_is_read_and_a_newer_one_left_alone() {
        let hero = Hero { level: 7, ..Default::default() };
        let f = SaveFile { version: VERSION, hero, roster: BTreeMap::new() };
        let mut v = serde_json::to_value(&f).unwrap();
        assert_eq!(parse(&v.to_string()).unwrap().0.level, 7);
        // The first builds had no roster, and heroes no character, tree or stash.
        v.as_object_mut().unwrap().remove("roster");
        for k in ["character", "tree", "stash", "masteries", "max_depth"] {
            v["hero"].as_object_mut().unwrap().remove(k);
        }
        assert_eq!(parse(&v.to_string()).unwrap().0.level, 7);
        v["version"] = serde_json::json!(VERSION + 1);
        assert!(parse(&v.to_string()).is_err());
        assert!(parse("x").is_err());
        // What is left of one is no hero who begins: nothing is written over it.
        v["version"] = serde_json::json!(VERSION);
        for (k, left) in
            [("level", serde_json::json!(0)), ("level", serde_json::Value::Null), ("inventory", serde_json::Value::Null)]
        {
            let mut broken = v.clone();
            broken["hero"][k] = left;
            assert!(parse(&broken.to_string()).is_err(), "{k}");
        }
        assert!(parse(r#"{"version":1,"hero":{}}"#).is_err() && parse(r#"{"version":1}"#).is_err());
        v["roster"] = serde_json::json!({ "kestrel": { "level": 0 } });
        assert!(parse(&v.to_string()).is_err(), "nor another of theirs");
    }

    #[test]
    fn steps_are_saved_at_once_and_the_rest_now_and_then() {
        use pav_core::arpg::HeroHud;
        let frame = |level, kills| GameFrame { hero: Some(HeroHud { level, kills, ..Default::default() }), ..Default::default() };
        let mut k = Keeper::default();
        assert!(!k.due(&frame(1, 0), 20.0), "arriving is no step");
        assert!(k.due(&frame(2, 3), 21.0), "a level is");
        assert!(!k.due(&frame(3, 3), 21.02), "two in one go wait for each other");
        assert!(k.due(&frame(3, 3), 21.06));
        assert!(k.due(&frame(4, 3), 21.2), "two bought one after the other are both kept at once");
        assert!(!k.due(&frame(4, 3), 21.3));
        assert!(!k.due(&frame(4, 9), 24.0), "kills wait");
        assert!(k.due(&frame(4, 9), 32.0));
        assert!(!k.due(&frame(4, 9), 90.0), "nothing changed");
    }

    #[test]
    fn a_trials_hero_is_not_the_players() {
        let sim = pav_core::arpg::trials::trial_sim("pack", 3).unwrap();
        assert!(!sim.state.game.as_ref().unwrap().keeps_hero());
        assert!(!pav_core::Sim::new("trials", 1).unwrap().state.game.unwrap().keeps_hero());
        assert!(!pav_core::arpg::round::round_sim(3, "wanderer").state.game.unwrap().keeps_hero());
        assert!(pav_core::Sim::new("town", 1).unwrap().state.game.unwrap().keeps_hero());
    }
}
