//! Mixes everything heard into stereo: sounds (each rendered once per take and kept), music (a
//! track's bars laid out ahead of time, its parts faded by how intense the play is), a reverb
//! they share, and a gentle limit at the end. It runs in the audio callback, in the browser on
//! the page's own thread, so what it renders for later it renders a little at a time.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use crate::bank::{Bank, Music, Sound};
use crate::synth::{RATE, Render};

/// How loud (0..1): everything, and the two kinds of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volumes {
    pub master: f32,
    pub sfx: f32,
    pub music: f32,
}

impl Default for Volumes {
    fn default() -> Self {
        Self { master: 0.8, sfx: 1.0, music: 0.7 }
    }
}

/// The room around the listener: how long it rings (0..1), how soft its walls are, how much of
/// it is heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    pub size: f32,
    pub soft: f32,
    pub wet: f32,
}

impl Default for Space {
    fn default() -> Self {
        Self { size: 0.5, soft: 0.5, wet: 0.6 }
    }
}

/// One playing of a sound: how loud, how high (1 as written), where, and when.
#[derive(Clone, Copy, Debug)]
pub struct Play {
    pub gain: f32,
    pub pitch: f32,
    /// -1 left .. 1 right.
    pub pan: f32,
    pub delay: f32,
}

impl Default for Play {
    fn default() -> Self {
        Self { gain: 1.0, pitch: 1.0, pan: 0.0, delay: 0.0 }
    }
}

/// A sound's samples: one channel, or two when its layers stand apart.
struct Take {
    left: Vec<f32>,
    right: Option<Vec<f32>>,
}

/// Which samples: the sound, its take, and for a note its pitch and length.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    sound: Arc<str>,
    take: u32,
    freq: u32,
    hold: u32,
}

struct Voice {
    take: Arc<Take>,
    sound: Arc<str>,
    at: f64,
    step: f64,
    /// Output frames until it starts.
    wait: u64,
    gain: [f32; 2],
    wet: f32,
    /// How far the others step back for it (`Sound::over`).
    over: f32,
    /// A part of a deck: its fades hold for it.
    part: Option<(u32, usize)>,
}

/// A track being played.
struct Deck {
    id: u32,
    name: String,
    music: Arc<Music>,
    /// The next bar to lay out, and output frames until it begins (None: getting ready).
    bar: usize,
    until: Option<f64>,
    gain: f32,
    parts: Vec<f32>,
    leaving: bool,
}

/// A line being said: whose voice, and its syllables to come, each so many output frames after now.
struct Talk {
    voice: Arc<str>,
    left: VecDeque<(f64, Key, Play)>,
    wet: f32,
}

const BLOCK: usize = 64;
/// Samples rendered ahead for each one played: while a track waits for its first bar (a tenth of a desktop's core, for a
/// second or three), and otherwise.
const HURRY: f32 = 60.0;
const CALM: f32 = 9.0;
const MOST: usize = 72;
/// How many syllables are kept for the next time somebody says them (some 16 KB each).
const SAID: usize = 400;

pub struct Mixer {
    bank: Arc<Bank>,
    pub rate: f32,
    pub volumes: Volumes,
    pub space: Space,
    takes: HashMap<Key, Arc<Take>>,
    /// Renders to do ahead of time, a little in every block; and those for a track that may come, when there are no others.
    jobs: VecDeque<(Key, Render)>,
    spare: VecDeque<(Key, Render)>,
    /// Tracks that may come, whose first bars are not made ready yet (`Track::next`).
    foreseen: Vec<String>,
    voices: Vec<Voice>,
    decks: Vec<Deck>,
    decks_made: u32,
    talks: Vec<Talk>,
    /// The syllables kept, the longest unsaid first.
    said: VecDeque<Key>,
    intensity: f32,
    toward: f32,
    reverb: Reverb,
    seed: u32,
    plays: u32,
    /// How loud the effects are now: the music steps back a little for them.
    level: f32,
    /// What is left of the others while a sound they step back for begins (1 all).
    room: f32,
}

/// Seconds the others stay back from the beginning of such a sound.
const BACK: f64 = 0.3;

impl Mixer {
    pub fn new(bank: Arc<Bank>, rate: f32) -> Self {
        let mut m = Self {
            bank,
            rate,
            volumes: Volumes::default(),
            space: Space::default(),
            takes: HashMap::new(),
            jobs: VecDeque::new(),
            spare: VecDeque::new(),
            foreseen: Vec::new(),
            voices: Vec::new(),
            decks: Vec::new(),
            decks_made: 0,
            talks: Vec::new(),
            said: VecDeque::new(),
            intensity: 0.0,
            toward: 0.0,
            reverb: Reverb::new(rate),
            seed: 0x9e37_79b9,
            plays: 0,
            level: 0.0,
            room: 1.0,
        };
        m.warm();
        m
    }

    /// Every sound's first take, ahead of the first time it is needed.
    fn warm(&mut self) {
        let bank = self.bank.clone();
        for (name, s) in
            bank.sounds.iter().filter(|(_, s)| s.layers.iter().all(|l| l.freq.is_some() || l.wave == crate::synth::Wave::Noise))
        {
            let key = Key { sound: name.as_str().into(), take: 0, freq: 0, hold: 0 };
            self.later(key, s);
        }
    }

    pub fn set_bank(&mut self, bank: Arc<Bank>) {
        self.bank = bank;
        self.takes.clear();
        self.jobs.clear();
        self.spare.clear();
        self.talks.clear();
        self.said.clear();
        self.warm();
    }

    fn render_of(key: &Key, s: &Sound) -> Render {
        let hold = (key.hold > 0).then_some(key.hold as f32 / 100.0);
        let mut seed = 2_166_136_261u32 ^ key.take.wrapping_mul(0x9e37_79b9);
        for b in key.sound.bytes() {
            seed = (seed ^ b as u32).wrapping_mul(16_777_619);
        }
        Render::new(&s.layers, if key.freq > 0 { f32::from_bits(key.freq) } else { 440.0 }, 1.0, hold, seed)
    }

    fn later(&mut self, key: Key, s: &Sound) {
        if !self.takes.contains_key(&key) && !self.jobs.iter().any(|j| j.0 == key) {
            let begun = self.spare.iter().position(|j| j.0 == key).and_then(|i| self.spare.remove(i));
            self.jobs.push_back(begun.unwrap_or_else(|| (key.clone(), Self::render_of(&key, s))));
        }
    }

    fn take(&mut self, key: &Key, s: &Sound) -> Arc<Take> {
        if let Some(t) = self.takes.get(key) {
            return t.clone();
        }
        let begun = |jobs: &mut VecDeque<(Key, Render)>| jobs.iter().position(|j| j.0 == *key).and_then(|i| jobs.remove(i));
        let r = begun(&mut self.jobs).or_else(|| begun(&mut self.spare)).map_or_else(|| Self::render_of(key, s), |j| j.1);
        self.keep(key.clone(), r)
    }

    fn keep(&mut self, key: Key, r: Render) -> Arc<Take> {
        let (left, right) = r.all();
        let t = Arc::new(Take { right: (left != right).then_some(right), left });
        self.takes.insert(key, t.clone());
        t
    }

    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Plays a sound by name (or the nearest to it, `Bank::sound`).
    pub fn play(&mut self, name: &str, p: Play) {
        let bank = self.bank.clone();
        let Some((name, s)) = bank.sound(name) else {
            log::debug!("no sound '{name}'");
            return;
        };
        self.plays += 1;
        let key = Key { sound: name.into(), take: self.plays % s.takes.max(1), freq: 0, hold: 0 };
        let take = self.take(&key, s);
        let same = self.voices.iter().filter(|v| v.part.is_none() && *v.sound == *name).count();
        if same >= s.most.max(1)
            && let Some(i) = self.voices.iter().position(|v| v.part.is_none() && *v.sound == *name)
        {
            self.voices.remove(i);
        }
        let vary = (self.random() * 2.0 - 1.0) * s.vary / 12.0;
        let a = (p.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
        let gain = p.gain * s.volume * std::f32::consts::SQRT_2;
        self.add(Voice {
            take,
            sound: key.sound,
            at: 0.0,
            step: (RATE / self.rate * p.pitch * vary.exp2()) as f64,
            wait: (p.delay.max(0.0) * self.rate) as u64,
            gain: [a.cos() * gain, a.sin() * gain],
            wet: s.wet,
            // (As far as it is heard itself.)
            over: s.over * (p.gain * 2.0).clamp(0.0, 1.0),
            part: None,
        });
    }

    /// Says a line in a voice (a sound with a `voice` layer): a murmur, its rhythm and melody from the text.
    /// Who speaks again stops what they were saying.
    pub fn speak(&mut self, name: &str, text: &str, p: Play) {
        let bank = self.bank.clone();
        let Some((name, s)) = bank.sound(name).filter(|(_, s)| s.layers.iter().any(|l| l.wave == crate::synth::Wave::Voice))
        else {
            log::warn!("no voice '{name}': a sound with a layer of `wave = \"voice\"` (sound/sounds.toml, `voice`)");
            return;
        };
        self.talks.retain(|t| *t.voice != *name);
        self.voices.retain(|v| v.sound.strip_prefix(name).is_none_or(|rest| !rest.starts_with('~')));
        let beat = self.rate as f64 / s.pace.clamp(1.0, 20.0) as f64;
        let mut at = (p.delay.max(0.0) + 0.05) as f64 * self.rate as f64;
        let mut left = VecDeque::new();
        for syl in crate::voice::syllables(text) {
            at += syl.after as f64 * beat;
            // (Long or short by a few steps, so what was said once is there for the next time.)
            let long = (syl.long * 6.0).round() / 6.0;
            let hold = (long as f64 * beat / self.rate as f64 * 100.0) as u32;
            let key = Key { sound: format!("{name}~{}", syl.say).into(), take: 0, freq: 0, hold };
            self.later(key.clone(), &crate::voice::saying(s, &syl.say));
            self.said.retain(|k| *k != key);
            self.said.push_back(key.clone());
            left.push_back((
                at,
                key,
                Play { gain: p.gain * syl.loud * s.volume, pitch: p.pitch * syl.pitch, pan: p.pan, delay: 0.0 },
            ));
            at += long as f64 * beat;
        }
        self.talks.push(Talk { voice: name.into(), left, wet: s.wet });
        while self.said.len() > SAID {
            let oldest = self.said.pop_front().unwrap();
            self.takes.remove(&oldest);
            self.jobs.retain(|j| j.0 != oldest);
        }
    }

    /// Starts the syllables that are due within `frames`.
    fn talk(&mut self, frames: usize) {
        let bank = self.bank.clone();
        let mut talks = std::mem::take(&mut self.talks);
        for t in &mut talks {
            t.left.iter_mut().for_each(|s| s.0 -= frames as f64);
            while let Some((at, key, p)) = t.left.pop_front_if(|s| s.0 <= 0.0) {
                let Some((_, s)) = bank.sound(&t.voice) else { break };
                let said = key.sound.rsplit('~').next().unwrap_or("a").to_owned();
                let take = self.take(&key, &crate::voice::saying(s, &said));
                // (Dropped while it was still to be said: it is one of the last said now.)
                if !self.said.contains(&key) {
                    self.said.push_back(key.clone());
                }
                let a = (p.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
                let gain = p.gain * std::f32::consts::SQRT_2;
                self.add(Voice {
                    take,
                    sound: key.sound,
                    at: 0.0,
                    step: (RATE / self.rate * p.pitch) as f64,
                    wait: (at + frames as f64).max(0.0) as u64,
                    gain: [a.cos() * gain, a.sin() * gain],
                    wet: t.wet,
                    over: 0.0,
                    part: None,
                });
            }
        }
        talks.retain(|t| !t.left.is_empty());
        self.talks = talks;
    }

    fn add(&mut self, v: Voice) {
        if self.voices.len() >= MOST {
            // The oldest effect goes; music only when there is nothing else.
            let i = self.voices.iter().position(|v| v.part.is_none()).unwrap_or(0);
            self.voices.remove(i);
        }
        self.voices.push(v);
    }

    /// The track to play from now on (None: silence). The one before plays on until it is ready, and fades out under it.
    pub fn music(&mut self, name: Option<&str>) {
        if self.playing() == name {
            return;
        }
        // (What was to come instead doesn't.)
        self.decks.retain(|d| d.until.is_some());
        let here = self.decks.iter().position(|d| !d.leaving && Some(d.name.as_str()) == name);
        if let Some(i) = here {
            (0..self.decks.len()).filter(|k| *k != i).for_each(|k| self.decks[k].leaving = true);
            return;
        }
        let Some(music) = name.and_then(|n| self.bank.music.get(n)).cloned() else {
            return self.decks.iter_mut().for_each(|d| d.leaving = true);
        };
        self.foreseen = music.track.next.clone();
        self.decks_made += 1;
        let parts = music.track.parts.iter().map(|p| p.heard(self.toward)).collect();
        let deck = Deck {
            id: self.decks_made,
            name: name.unwrap().into(),
            music,
            bar: 0,
            until: None,
            gain: 0.0,
            parts,
            leaving: false,
        };
        self.ready_bar(&deck);
        self.decks.push(deck);
    }

    /// What is being played, or about to be.
    pub fn playing(&self) -> Option<&str> {
        self.decks.iter().rfind(|d| !d.leaving).map(|d| d.name.as_str())
    }

    /// How intense the play is (0 calm .. 1): parts of the track come and go by it.
    pub fn intensity(&mut self, v: f32) {
        self.toward = v.clamp(0.0, 1.0);
    }

    fn note_key(t: &crate::music::Track, part: usize, n: &crate::music::Note, s: &Sound) -> Key {
        let bar = 60.0 / t.bpm * t.beats;
        let held = s.layers.iter().any(|l| l.sustain > 0.0);
        let hold = if held { (n.len * bar * t.parts[part].gate * 100.0).round().max(1.0) as u32 } else { 0 };
        Key { sound: n.sound.as_str().into(), take: 0, freq: if n.freq > 0.0 { n.freq.to_bits() } else { 0 }, hold }
    }

    /// Has the notes of a deck's next bar rendered in time.
    fn ready_bar(&mut self, d: &Deck) {
        let bank = self.bank.clone();
        for (i, bars) in d.music.bars.iter().enumerate() {
            for n in &bars[d.bar % bars.len()] {
                if let Some(s) = bank.sounds.get(&n.sound) {
                    self.later(Self::note_key(&d.music.track, i, n, s), s);
                }
            }
        }
    }

    /// With nothing else to do: the first bar of a track that may come next.
    fn foresee(&mut self, mut budget: usize) {
        let bank = self.bank.clone();
        while budget > 0 {
            let Some((_, r)) = self.spare.front_mut() else {
                let Some(m) = self.foreseen.pop().and_then(|n| bank.music.get(&n)) else { return };
                for (i, bars) in m.bars.iter().enumerate() {
                    for (n, s) in bars[0].iter().filter_map(|n| Some((n, bank.sounds.get(&n.sound)?))) {
                        let key = Self::note_key(&m.track, i, n, s);
                        if !self.takes.contains_key(&key) && !self.spare.iter().any(|j| j.0 == key) {
                            let r = Self::render_of(&key, s);
                            self.spare.push_back((key, r));
                        }
                    }
                }
                continue;
            };
            budget = budget.saturating_sub(r.more(budget).max(1));
            if r.done() {
                let (key, r) = self.spare.pop_front().unwrap();
                self.keep(key, r);
            }
        }
    }

    /// Lays out a bar that begins `at` output frames from now.
    fn lay_bar(&mut self, d: &Deck, at: f64) {
        let bank = self.bank.clone();
        let t = &d.music.track;
        let bar = (60.0 / t.bpm * t.beats * self.rate) as f64;
        for (i, bars) in d.music.bars.iter().enumerate() {
            let p = &t.parts[i];
            for n in &bars[d.bar % bars.len()] {
                let Some(s) = bank.sounds.get(&n.sound) else { continue };
                if n.chance < 1.0 && self.random() > n.chance {
                    continue;
                }
                let key = Self::note_key(&d.music.track, i, n, s);
                let take = self.take(&key, s);
                // Nobody plays quite on time, or twice as loud.
                let late = self.random() * 0.012;
                let eighth = n.at * t.beats * 2.0;
                let swing = if (eighth.round() as i32) % 2 == 1 && (eighth - eighth.round()).abs() < 0.01 {
                    t.swing * 0.5 / t.beats
                } else {
                    0.0
                };
                let gain = p.volume * t.volume * s.volume * n.loud * (0.92 + 0.16 * self.random()) * std::f32::consts::SQRT_2;
                let a = (p.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
                self.add(Voice {
                    take,
                    sound: key.sound,
                    at: 0.0,
                    step: (RATE / self.rate) as f64,
                    wait: (at + (n.at + swing) as f64 * bar + (late * self.rate) as f64) as u64,
                    gain: [a.cos() * gain, a.sin() * gain],
                    wet: p.wet.unwrap_or(t.wet),
                    over: 0.0,
                    part: Some((d.id, i)),
                });
            }
        }
    }

    fn sequence(&mut self, frames: usize) {
        let secs = frames as f32 / self.rate;
        self.intensity +=
            (self.toward - self.intensity) * (1.0 - (-secs / if self.toward > self.intensity { 0.5 } else { 2.5 }).exp());
        let mut decks = std::mem::take(&mut self.decks);
        let mut begins = None;
        for d in &mut decks {
            let aim = if d.leaving || d.until.is_none() { 0.0 } else { 1.0 };
            d.gain += (aim - d.gain).clamp(-secs / 2.5, secs / 1.2);
            for (g, p) in d.parts.iter_mut().zip(&d.music.track.parts) {
                *g += (p.heard(self.intensity) - *g) * (1.0 - (-secs / 0.35).exp());
            }
            match &mut d.until {
                None => {
                    // It begins once its first bar is ready.
                    if self.jobs.is_empty() || !self.waits_for(d) {
                        d.until = Some(self.rate as f64 * 0.05);
                        begins = Some(d.id);
                    }
                }
                Some(u) => {
                    *u -= frames as f64;
                    if *u <= frames as f64 * 2.0 {
                        let at = *u;
                        self.lay_bar(d, at.max(0.0));
                        let t = &d.music.track;
                        d.until = Some(at + (60.0 / t.bpm * t.beats * self.rate) as f64);
                        d.bar += 1;
                        self.ready_bar(d);
                    }
                }
            }
        }
        if let Some(new) = begins {
            decks.iter_mut().filter(|d| d.id != new).for_each(|d| d.leaving = true);
        }
        decks.retain(|d| !(d.leaving && d.gain <= 0.0));
        self.decks = decks;
        self.voices.retain(|v| v.part.is_none_or(|(id, _)| self.decks.iter().any(|d| d.id == id)));
    }

    fn waits_for(&self, d: &Deck) -> bool {
        d.music.bars.iter().enumerate().any(|(i, bars)| {
            bars[d.bar % bars.len()].iter().any(|n| {
                self.bank.sounds.get(&n.sound).is_some_and(|s| {
                    let key = Self::note_key(&d.music.track, i, n, s);
                    self.jobs.iter().any(|j| j.0 == key)
                })
            })
        })
    }

    /// Renders into an interleaved stereo buffer (overwrites).
    pub fn render(&mut self, out: &mut [f32]) {
        for block in out.chunks_mut(BLOCK * 2) {
            self.block(block);
        }
    }

    fn block(&mut self, out: &mut [f32]) {
        let n = out.len() / 2;
        // What is needed later, a little now: music first (it is on the clock), and quickly when nothing plays without it.
        let waits = self.decks.iter().any(|d| d.until.is_none());
        let mut budget = (n as f32 * if waits { HURRY } else { CALM } * RATE / self.rate) as usize;
        if self.jobs.is_empty() {
            self.foresee(budget);
        }
        while budget > 0
            && let Some(i) = self.jobs.iter().position(|j| j.0.freq > 0).or(if self.jobs.is_empty() { None } else { Some(0) })
        {
            let used = self.jobs[i].1.more(budget);
            budget = budget.saturating_sub(used);
            if self.jobs[i].1.done() {
                let (key, r) = self.jobs.remove(i).unwrap();
                self.keep(key, r);
            }
        }
        self.sequence(n);
        self.talk(n);
        let mut fx = [[0.0f32; BLOCK]; 2];
        let mut tune = [[0.0f32; BLOCK]; 2];
        let mut send = [0.0f32; BLOCK];
        // The effects' level a moment ago: the music steps back up to a third for it.
        let duck = 1.0 - 0.35 * (self.level * 3.0).min(1.0);
        // (Back at once, and forward again over a quarter of a second.)
        // (Not for one that the player has turned off.)
        let begins = self.voices.iter().filter(|v| v.wait == 0 && v.at < BACK * RATE as f64);
        let room = 1.0 - begins.map(|v| v.over).fold(0.0, f32::max) * (self.volumes.sfx * 2.0).clamp(0.0, 1.0);
        self.room += (room - self.room) * if room < self.room { 0.5 } else { 0.006 };
        for v in &mut self.voices {
            let mut from = 0;
            if v.wait > 0 {
                let w = v.wait.min(n as u64);
                v.wait -= w;
                from = w as usize;
                if from == n {
                    continue;
                }
            }
            let (bus, g) = match v.part {
                Some((id, part)) => {
                    let g = self.decks.iter().find(|d| d.id == id).map_or(0.0, |d| d.gain * d.parts[part]);
                    (&mut tune, g * self.volumes.music * duck)
                }
                None => (&mut fx, self.volumes.sfx),
            };
            let g = if v.over > 0.0 { g } else { g * self.room };
            let (gl, gr) = (v.gain[0] * g, v.gain[1] * g);
            let left = &v.take.left;
            let right = v.take.right.as_ref().unwrap_or(left);
            for i in from..n {
                let k = v.at as usize;
                if k + 1 >= left.len() {
                    v.at = left.len() as f64;
                    break;
                }
                let f = (v.at - k as f64) as f32;
                let l = (left[k] + (left[k + 1] - left[k]) * f) * gl;
                let r = (right[k] + (right[k + 1] - right[k]) * f) * gr;
                bus[0][i] += l;
                bus[1][i] += r;
                send[i] += (l + r) * v.wet;
                v.at += v.step;
            }
        }
        self.voices.retain(|v| (v.at as usize) + 1 < v.take.left.len());
        let loud = fx.iter().flat_map(|side| &side[..n]).fold(0.0f32, |m, s| m.max(s.abs()));
        self.level += (loud - self.level) * if loud > self.level { 0.2 } else { 0.004 };
        let (rl, rr) = self.reverb.block(&send[..n], &self.space);
        for (i, frame) in out.chunks_mut(2).enumerate() {
            for (c, s) in frame.iter_mut().enumerate() {
                let wet = if c == 0 { rl[i] } else { rr[i] };
                let v = (fx[c.min(1)][i] + tune[c.min(1)][i] + wet) * self.volumes.master;
                // Straight through up to half, then bending toward full.
                let a = v.abs();
                *s = if a < 0.5 { v } else { v.signum() * (0.5 + 0.5 * ((a - 0.5) * 2.0).tanh()) };
            }
        }
    }

    pub fn active(&self) -> usize {
        self.voices.len()
    }
}

/// A room's echoes (Schroeder's, as Freeverb arranges them): eight combs and four all-passes.
struct Reverb {
    combs: [[(Vec<f32>, usize, f32); 8]; 2],
    passes: [[(Vec<f32>, usize); 4]; 2],
    left: [f32; BLOCK],
    right: [f32; BLOCK],
}

impl Reverb {
    fn new(rate: f32) -> Self {
        let k = rate / 44_100.0;
        let len = |n: usize, side: usize| ((n + side * 23) as f32 * k) as usize;
        let comb = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
        let pass = [556, 441, 341, 225];
        Self {
            combs: std::array::from_fn(|s| std::array::from_fn(|i| (vec![0.0; len(comb[i], s)], 0, 0.0))),
            passes: std::array::from_fn(|s| std::array::from_fn(|i| (vec![0.0; len(pass[i], s)], 0))),
            left: [0.0; BLOCK],
            right: [0.0; BLOCK],
        }
    }

    fn block(&mut self, input: &[f32], space: &Space) -> (&[f32; BLOCK], &[f32; BLOCK]) {
        let keep = 0.7 + 0.28 * space.size.clamp(0.0, 1.0);
        let soft = space.soft.clamp(0.0, 1.0) * 0.6;
        for (side, out) in [&mut self.left, &mut self.right].into_iter().enumerate() {
            for (i, x) in input.iter().enumerate() {
                // (Never quite silent: numbers too small to count are slow ones.)
                let x = x * 0.02 + 1e-18;
                let mut s = 0.0;
                for (buf, at, low) in &mut self.combs[side] {
                    let y = buf[*at];
                    s += y;
                    *low = y * (1.0 - soft) + *low * soft;
                    buf[*at] = x + *low * keep;
                    *at = if *at + 1 == buf.len() { 0 } else { *at + 1 };
                }
                for (buf, at) in &mut self.passes[side] {
                    let y = buf[*at];
                    buf[*at] = s + y * 0.5;
                    s = y - s;
                    *at = if *at + 1 == buf.len() { 0 } else { *at + 1 };
                }
                out[i] = s * space.wet;
            }
        }
        (&self.left, &self.right)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cry of pain is heard over any noise: what else there is steps back for a moment, and comes forward again.
    #[test]
    fn what_matters_is_heard_over_the_rest() {
        let bank = Arc::new(Bank::load(""));
        let quiet = Play { gain: 0.5, ..Default::default() };
        let of = |names: &[&str]| -> Vec<f32> {
            let mut m = Mixer::new(bank.clone(), 24_000.0);
            m.space = Space { wet: 0.0, ..Default::default() };
            names.iter().for_each(|n| m.play(n, quiet));
            let mut out = vec![0.0f32; 24_000 * 2];
            m.render(&mut out);
            out
        };
        // (Both together less the cry alone is the rest as it sounds under it. Takes are dealt in turn: the cry comes second.)
        let (rest, both) = (of(&["explosion", "none"]), of(&["explosion", "hurt"]));
        let cry = of(&["none", "hurt"]);
        let level = |a: &[f32]| (a.iter().map(|x| x * x).sum::<f32>() / a.len() as f32).sqrt();
        let under: Vec<f32> = both.iter().zip(&cry).map(|(b, c)| b - c).collect();
        let at = |secs: [f32; 2]| (secs[0] * 48_000.0) as usize..(secs[1] * 48_000.0) as usize;
        let share = |t: [f32; 2]| level(&under[at(t)]) / level(&rest[at(t)]).max(1e-6);
        assert!(share([0.03, 0.2]) < 0.6, "{} of it is left", share([0.03, 0.2]));
    }

    /// Music begins soon after it is asked for, one track hands over to the next without a gap, and what was likely to come is
    /// there at once.
    #[test]
    fn music_begins_soon_and_leaves_no_gap() {
        let bank = Arc::new(Bank::load(""));
        // Seconds from now until a track's own notes sound, and the longest silence until then.
        let until = |m: &mut Mixer, most: f32| {
            let (mut out, mut secs, mut still, mut gap) = (vec![0.0f32; 512], 0.0f32, 0.0f32, 0.0f32);
            loop {
                m.render(&mut out);
                secs += 256.0 / 48_000.0;
                still = if out.iter().all(|s| s.abs() < 1e-4) { still + 256.0 / 48_000.0 } else { 0.0 };
                gap = gap.max(still);
                let new = m.decks.last().is_some_and(|d| d.until.is_some() && d.gain > 0.0);
                if new && still == 0.0 || secs > most {
                    return (secs, gap);
                }
            }
        };
        for name in bank.music.keys() {
            let mut m = Mixer::new(bank.clone(), 48_000.0);
            m.music(Some(name));
            let (secs, _) = until(&mut m, 9.0);
            assert!(secs < 4.0, "{name} begins after {secs} s");
        }
        let mut m = Mixer::new(bank.clone(), 48_000.0);
        m.space = Space { wet: 0.0, ..Default::default() };
        m.music(Some("plaza"));
        let mut out = vec![0.0f32; 48_000 * 2];
        (0..40).for_each(|_| m.render(&mut out));
        for (name, soon) in [("depths", 0.3), ("trials", 4.0), ("town", 0.3)] {
            m.music(Some(name));
            let (secs, gap) = until(&mut m, 9.0);
            assert!(secs < soon && gap < 0.3, "{name}: after {secs} s, {gap} s of them silent");
            assert_eq!(m.playing(), Some(name));
            (0..4).for_each(|_| m.render(&mut out));
            assert_eq!(m.decks.iter().filter(|d| !d.leaving).count(), 1);
        }
        // Somebody who changes their mind goes on with what was playing.
        m.music(Some("boss"));
        m.music(Some("town"));
        assert!(m.playing() == Some("town") && m.decks.len() == 1 && m.decks[0].bar > 0);
    }

    /// What makes the rest step back does so as far as it is heard: one far off a little, one turned off not at all.
    #[test]
    fn nothing_steps_back_for_what_nobody_hears() {
        let bank = Arc::new(Bank::load(""));
        let least = |sfx: f32, gain: f32| {
            let mut m = Mixer::new(bank.clone(), 24_000.0);
            m.volumes.sfx = sfx;
            m.play("hurt", Play { gain, ..Default::default() });
            let (mut out, mut least) = (vec![0.0f32; 128], 1.0f32);
            for _ in 0..60 {
                m.render(&mut out);
                least = least.min(m.room);
            }
            least
        };
        assert!(least(1.0, 1.0) < 0.5 && least(0.0, 1.0) > 0.99 && least(1.0, 0.06) > 0.9);
    }

    /// A line is heard from its first syllable to its last, whoever speaks again drops what they were saying, and a
    /// long evening of talk keeps no more than the syllables said last.
    #[test]
    fn a_line_is_said_and_talk_without_end_stays_small() {
        let mut m = Mixer::new(Arc::new(Bank::load("")), 24_000.0);
        let mut out = vec![0.0f32; 2400];
        let mut loud = |m: &mut Mixer, tenths: usize| -> Vec<bool> {
            let heard = |out: &[f32]| out.iter().fold(0.0f32, |a, b| a.max(b.abs())) > 0.01;
            (0..tenths)
                .map(|_| {
                    m.render(&mut out);
                    heard(&out)
                })
                .collect()
        };
        loud(&mut m, 40);
        m.speak("voice.man", "Who goes there? Speak, friend, or turn back.", Play::default());
        let said = loud(&mut m, 60);
        let (first, last) = (said.iter().position(|h| *h).unwrap(), said.iter().rposition(|h| *h).unwrap());
        assert!(first < 2 && (20..55).contains(&last), "{first}..{last} tenths of a second");
        // Cut short by one word.
        m.speak("voice.man", "Who goes there? Speak, friend, or turn back.", Play::default());
        loud(&mut m, 5);
        m.speak("voice.man", "No.", Play::default());
        let said = loud(&mut m, 30);
        assert!(said.iter().rposition(|h| *h).unwrap() < 12);
        while !m.jobs.is_empty() {
            loud(&mut m, 1);
        }
        let before = m.takes.len();
        for i in 0..900u32 {
            let word = |k: u32| char::from(b'a' + (i.wrapping_mul(k).wrapping_add(k) % 26) as u8);
            let line: String = (1..40).map(|k| if k % 5 == 0 { ' ' } else { word(k * 7919) }).collect();
            m.speak(["voice.man", "voice.woman", "voice.ogre"][i as usize % 3], &line, Play::default());
            loud(&mut m, 2);
        }
        assert!(m.said.len() <= SAID && m.takes.len() <= before + SAID, "{} kept", m.takes.len());
    }
}
