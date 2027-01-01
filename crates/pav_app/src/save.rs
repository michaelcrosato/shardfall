//! What is kept of a player: the hero (level, gear, bags, stash, passives, potions, waypoints)
//! with the heroes of the other playable characters waiting in the Hall of Heroes, and the best
//! runs in the trials, each a JSON value of its own: files next to the executable, or the
//! browser's local storage, where 52in1 carries them from device to device (AI Hub Saves v1,
//! docs/AI_HUB.md). The hero is written after every step forward and as the page is hidden, never
//! before play begins (`Keeper`), and read whenever a game scene starts. A save this build can't
//! read stays as it is until the player agrees to replace it.

use std::collections::BTreeMap;
use std::sync::Mutex;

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
struct Slot(std::borrow::Cow<'static, str>);

const fn slot(name: &'static str) -> Slot {
    Slot(std::borrow::Cow::Borrowed(name))
}

const HERO: Slot = slot("shardfall_save");
const BEST: Slot = slot("shardfall_best");
const PREFS: Slot = slot("shardfall_prefs");

impl Slot {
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

/// The hero as it was last read or written here.
#[derive(Default)]
struct Stored {
    text: Option<String>,
    /// Something is there that this build can't read: nothing is written over it.
    unreadable: bool,
    /// The last write failed (and was logged).
    full: bool,
}

static STORED: Mutex<Stored> = Mutex::new(Stored { text: None, unreadable: false, full: false });

/// What there is to go on with.
pub enum Saved {
    Nothing,
    Hero(Box<Hero>, BTreeMap<String, Hero>),
    /// A newer build's, or damaged.
    Unreadable,
}

fn parse(text: &str) -> Result<(Hero, BTreeMap<String, Hero>), String> {
    let version = serde_json::from_str::<serde_json::Value>(text).ok().and_then(|v| v["version"].as_u64());
    if version.is_some_and(|v| v > VERSION as u64) {
        return Err(format!("version {} (this build reads up to {VERSION})", version.unwrap()));
    }
    serde_json::from_str::<SaveFile>(text).map(|f| (f.hero, f.roster)).map_err(|e| e.to_string())
}

/// The saved hero and the others waiting in the hall.
pub fn load() -> Saved {
    let text = HERO.read();
    let mut stored = STORED.lock().unwrap();
    stored.unreadable = false;
    stored.text = text;
    match stored.text.as_deref().map(parse) {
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

/// The last save didn't go through (the storage is full, or closed to the game): it is tried
/// again while playing.
pub fn failing() -> bool {
    STORED.lock().unwrap().full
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
        stored.full = false;
        return true;
    }
    if !HERO.write(&text) {
        if !std::mem::replace(&mut stored.full, true) {
            log::warn!("the hero could not be saved");
        }
        return false;
    }
    stored.full = false;
    stored.text = Some(text);
    true
}

/// The player starts anew, over whatever is there: the next save takes its place.
pub fn replace() {
    let mut stored = STORED.lock().unwrap();
    stored.unreadable = false;
    stored.text = None;
}

/// Where a game of `pav_core::games` keeps its own (`Game::keep`): `<key>_save`.
fn kept(key: &str) -> Slot {
    Slot(format!("{key}_save").into())
}

/// Saves the running game's hero, where it is the player's own, a run's best, or what a `games`
/// game keeps.
pub fn save_from(sim: &pav_core::Sim) {
    if let Some((key, Some(v))) = sim.play().map(|g| (g.key(), g.keep())) {
        static LAST: Mutex<String> = Mutex::new(String::new());
        let (text, mut last) = (v.to_string(), LAST.lock().unwrap());
        if *last != text && kept(key).write(&text) {
            *last = text;
        }
    }
    let Some(g) = &sim.state.game else { return };
    if let Some(run) = g.run.as_ref().filter(|r| r.beaten) {
        keep_best(run.best);
    }
    if g.keeps_hero() {
        write(&g.hero, &g.roster);
    }
}

/// Puts what was saved into a freshly built game scene: the player's hero, a run's best.
pub fn restore_into(sim: &mut pav_core::Sim) -> Option<u32> {
    if let Some(g) = &mut sim.state.play
        && let Some(v) = kept(g.key()).read().and_then(|t| serde_json::from_str(&t).ok())
    {
        g.restore(&v);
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
    BEST.read().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Keeps a run's best (never a lower one over it, nor anything over a newer build's); true when
/// there is nothing left to keep.
fn keep_best(run: u32) -> bool {
    let old = best();
    if run <= old.run || old.version > VERSION {
        return true;
    }
    let b = Best { version: VERSION, run };
    BEST.write(&serde_json::to_string(&b).unwrap_or_default())
}

/// Decides when the hero is written while playing: within a second of a step forward (a level,
/// a find, a purchase, a skill or passive, another place), and every ten seconds while anything
/// else changes (gold, kills, experience) or the last save didn't go through.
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
            // (At once; where that fails, again each second.)
            if run.beaten && run.best > self.run && now >= self.last {
                match keep_best(run.best) {
                    true => self.run = run.best,
                    false => self.last = now + 1.0,
                }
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
        let due = (self.waiting && since >= 1.0) || ((seen.rest != new.rest || failing()) && since >= 10.0);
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

    #[test]
    fn a_save_that_fails_is_tried_again_until_it_goes_through() {
        use pav_core::arpg::HeroHud;
        let full = |v| SHELF.with_borrow_mut(|s| s.full = v);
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
        assert!(failing() && matches!(load(), Saved::Nothing), "it says so");
        full(false);
        play(&mut sim, &mut k, 30, 60);
        assert!(!failing());
        assert!(matches!(load(), Saved::Hero(h, _) if h.level == 5), "and nothing was lost");
        let tries = SHELF.with_borrow(|s| s.tries);
        play(&mut sim, &mut k, 60, 90);
        assert_eq!(SHELF.with_borrow(|s| s.tries), tries, "nothing changed, nothing written");
    }

    #[test]
    fn a_runs_best_is_kept_as_the_page_goes_and_after_a_failure() {
        let mut sim = pav_core::Sim::new("trials", 1).unwrap();
        let g = sim.state.game.as_mut().unwrap();
        let run = g.run.as_mut().unwrap();
        (run.cleared, run.best, run.beaten) = (4, 4, true);
        save_from(&sim);
        assert_eq!(best().run, 4);
        SHELF.with_borrow_mut(|s| s.full = true);
        sim.state.game.as_mut().unwrap().run.as_mut().unwrap().best = 6;
        let frame = sim.frame().game.unwrap();
        let mut k = Keeper::default();
        k.due(&frame, 1.0);
        assert_eq!(best().run, 4);
        SHELF.with_borrow_mut(|s| s.full = false);
        k.due(&frame, 1.5);
        assert_eq!(best().run, 4, "each second, not each frame");
        k.due(&frame, 2.1);
        assert_eq!(best().run, 6);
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
    }

    #[test]
    fn steps_are_saved_within_a_second_and_the_rest_now_and_then() {
        use pav_core::arpg::HeroHud;
        let frame = |level, kills| GameFrame { hero: Some(HeroHud { level, kills, ..Default::default() }), ..Default::default() };
        let mut k = Keeper::default();
        assert!(!k.due(&frame(1, 0), 20.0), "arriving is no step");
        assert!(!k.due(&frame(2, 3), 20.5));
        assert!(k.due(&frame(2, 3), 21.0), "a level is");
        assert!(!k.due(&frame(2, 9), 24.0), "kills wait");
        assert!(k.due(&frame(2, 9), 31.0));
        assert!(!k.due(&frame(2, 9), 90.0), "nothing changed");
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
