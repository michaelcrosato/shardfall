//! Every sound and piece of music by name, read from text: `sound/sounds.toml` and
//! `sound/music.toml` (from the repository when the program runs there, so an edit is heard
//! without a rebuild, else as built in), and a game's own on top (`pav_core::games::Game::SOUNDS`:
//! one file with `[sound.NAME]` and `[music.NAME]` tables, in the same formats).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Deserialize;

use crate::music::{Note, Track, bars};
use crate::synth::Layer;

/// A sound: layers played together. Also an instrument, when it has layers without a `freq`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sound {
    pub volume: f32,
    /// How far each time it is played differs in pitch (semitones, either way).
    pub vary: f32,
    /// How many different takes of its noise are made and dealt in turn.
    pub takes: u32,
    /// How much of it goes through the reverb (0..1).
    pub wet: f32,
    /// At most this many at once: one more ends the oldest.
    pub most: usize,
    /// How far the other effects and the music step back as it begins (0 not at all .. 1 gone): what has to be heard in
    /// any noise.
    pub over: f32,
    /// A voice: how many syllables a second it speaks (`SimEvent::speak`).
    pub pace: f32,
    #[serde(rename = "layer")]
    pub layers: Vec<Layer>,
}

impl Default for Sound {
    fn default() -> Self {
        Self { volume: 1.0, vary: 0.6, takes: 3, wet: 0.15, most: 6, over: 0.0, pace: 6.0, layers: Vec::new() }
    }
}

/// A track with its notes read.
#[derive(Clone, Debug)]
pub struct Music {
    pub track: Track,
    pub bars: Vec<Vec<Vec<Note>>>,
}

#[derive(Clone, Debug, Default)]
pub struct Bank {
    pub sounds: BTreeMap<String, Arc<Sound>>,
    pub music: BTreeMap<String, Arc<Music>>,
    /// What could not be read, and why (the rest can).
    pub problems: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct File {
    sound: BTreeMap<String, toml::Table>,
    music: BTreeMap<String, toml::Table>,
}

/// `[sound.strike.fire]` is a table in the table `[sound.strike]`, which is a sound too: each
/// table with its name, the tables in it taken out.
fn flatten(name: String, mut t: toml::Table, out: &mut Vec<(String, toml::Table)>) {
    let inner: Vec<String> = t.iter().filter(|(_, v)| v.is_table()).map(|(k, _)| k.clone()).collect();
    for k in inner {
        if let Some(toml::Value::Table(v)) = t.remove(&k) {
            flatten(format!("{name}.{k}"), v, out);
        }
    }
    if !t.is_empty() {
        out.push((name, t));
    }
}

impl Bank {
    /// Adds what a file has; a name it has already is replaced.
    pub fn add(&mut self, text: &str) {
        let file: File = match toml::from_str(text) {
            Ok(f) => f,
            Err(e) => return self.problems.push(e.to_string()),
        };
        let mut named = Vec::new();
        file.sound.into_iter().for_each(|(k, t)| flatten(k, t, &mut named));
        for (name, t) in named {
            match t.try_into::<Sound>() {
                Ok(s) => drop(self.sounds.insert(name, Arc::new(s))),
                Err(e) => self.problems.push(format!("sound {name}: {e}")),
            }
        }
        for (name, t) in file.music {
            match self.read_music(t) {
                Ok(m) => drop(self.music.insert(name, Arc::new(m))),
                Err(e) => self.problems.push(format!("music {name}: {e}")),
            }
        }
    }

    fn read_music(&self, t: toml::Table) -> Result<Music, String> {
        let track: Track = t.try_into().map_err(|e| e.to_string())?;
        let mut all = Vec::new();
        for (i, p) in track.parts.iter().enumerate() {
            let what = format!("part {} ({})", i + 1, if p.sound.is_empty() { "kit" } else { &p.sound });
            let b = bars(p).map_err(|e| format!("{what}: {e}"))?;
            if let Some(n) = b.iter().flatten().find(|n| !self.sounds.contains_key(&n.sound)) {
                return Err(format!("{what}: no sound '{}'", n.sound));
            }
            all.push(b);
        }
        Ok(Music { track, bars: all })
    }

    /// What is heard while the game `key` of `pav_core::games` is played, or none of them.
    pub fn of(key: Option<&str>) -> Bank {
        Bank::load(key.and_then(pav_core::games::find).map_or("", |g| g.sounds))
    }

    /// The engine's own sounds and music, with a game's (`extra`) on top.
    pub fn load(extra: &str) -> Bank {
        let built_in = [include_str!("../../../sound/sounds.toml"), include_str!("../../../sound/music.toml")];
        let mut bank = Bank::default();
        for (path, text) in ["sound/sounds.toml", "sound/music.toml"].iter().zip(built_in) {
            bank.add(pav_core::games::repo_file(path).as_deref().unwrap_or(text));
        }
        bank.add(extra);
        bank.problems.iter().for_each(|p| log::warn!("sounds: {p}"));
        bank
    }

    /// The sound's name, or the nearest that there is: `step.wood` is `step` where it has no
    /// wood of its own.
    pub fn sound(&self, name: &str) -> Option<(&str, &Arc<Sound>)> {
        let mut n = name;
        loop {
            if let Some((k, s)) = self.sounds.get_key_value(n) {
                return Some((k, s));
            }
            n = n.rsplit_once('.')?.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engines_sounds_and_music_read() {
        let b = Bank::load("");
        assert!(b.problems.is_empty(), "{:#?}", b.problems);
        // Every sound an event can ask for is there.
        for e in ["strike", "spell", "blast"] {
            for k in ["", ".fire", ".cold", ".lightning", ".poison"] {
                assert!(b.sounds.contains_key(&format!("{e}{k}")), "{e}{k}");
            }
        }
        assert_eq!(b.sound("strike.acid").unwrap().0, "strike");
    }

    #[test]
    fn a_games_own_go_on_top_and_mistakes_are_named() {
        let own = "[sound.jump]\nlayer = [{ freq = 100 }]\n[sound.odd]\nlayers = 3\n[music.mine]\nbpm = 100\n[[music.mine.part]]\nsound = 'inst.nope'\nnotes = 'C3'";
        let b = Bank::load(own);
        assert_eq!(b.sounds["jump"].layers.len(), 1);
        assert_eq!(b.problems.len(), 2, "{:?}", b.problems);
        assert!(b.problems[1].contains("no sound 'inst.nope'"));
    }
}
