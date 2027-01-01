//! From a sound's description to its samples. A sound is a few layers played together; a layer
//! is an oscillator (or noise, a plucked string, a bell), an envelope, a pitch glide and a
//! filter. Everything is rendered once, at half the usual rate, and kept (`crate::mixer`), so a
//! layer may be as rich as it likes.

use serde::Deserialize;

use crate::voice::{Throat, spelled};

/// Samples a second of every rendered sound (the mixer plays them at the output's own rate).
pub const RATE: f32 = 24_000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wave {
    #[default]
    Sine,
    Triangle,
    Saw,
    Square,
    Noise,
    /// One sine bent by another (`fm`): bells, glass, metal.
    Fm,
    /// A plucked string (Karplus-Strong): harp, lute. `damp` 0 rings, 1 is a thud.
    Pluck,
    /// A throat (`voice`): `say` spells it, `size`, `breath` and `growl` are whose it is.
    Voice,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Filter {
    #[default]
    Low,
    Band,
    High,
}

/// A value that stays, or goes from one to another over the sound: `800` or `[800, 200]`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Ramp {
    One(f32),
    Two([f32; 2]),
}

impl Ramp {
    fn ends(&self) -> (f32, f32) {
        match *self {
            Ramp::One(v) => (v, v),
            Ramp::Two([a, b]) => (a, b),
        }
    }
    /// At `k` (0..1) of the way, in even steps of pitch.
    pub(crate) fn at(&self, k: f32) -> f32 {
        let (a, b) = self.ends();
        if a == b { a } else { a.max(1.0) * (b.max(1.0) / a.max(1.0)).powf(k.clamp(0.0, 1.0)) }
    }
}

/// One layer of a sound (sound/sounds.toml documents every field).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Layer {
    pub wave: Wave,
    /// Hz. Left out in an instrument: the note's own pitch, times `ratio`.
    pub freq: Option<Ramp>,
    pub ratio: f32,
    /// Seconds the pitch takes from the first to the second `freq` (0: as long as the sound).
    pub glide: f32,
    /// Square: the share of the cycle that is high.
    pub duty: f32,
    /// `[ratio, depth, decay]`: the second sine's pitch against the first, how far it bends it,
    /// and the seconds until that has faded to a third.
    pub fm: [f32; 3],
    pub damp: f32,
    /// Copies side by side, a little out of tune (cents): a wider, warmer tone.
    pub voices: u8,
    pub detune: f32,
    /// `[times a second, cents]`.
    pub vibrato: [f32; 2],
    pub delay: f32,
    pub attack: f32,
    /// Seconds to fall to `sustain` (0..1), there for `hold` (a note: its own length), then
    /// `release` to silence.
    pub decay: f32,
    pub sustain: f32,
    pub hold: f32,
    pub release: f32,
    pub volume: f32,
    pub filter: Filter,
    pub cutoff: Ramp,
    /// 0..1: how much the filter rings at its cutoff.
    pub ring: f32,
    /// -1 left .. 1 right.
    pub pan: f32,
    /// Voice: the sounds it makes one after another (vowels a e i o u; h s f m n l r w y, and b d k that pop).
    pub say: String,
    /// The throat: 1 a man's, 0.85 a woman's, 0.7 a child's, 1.5 an ogre's.
    pub size: f32,
    /// 0 a clear voice .. 1 a whisper.
    pub breath: f32,
    /// 0 smooth .. 1 a beast's.
    pub growl: f32,
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            wave: Wave::Sine,
            freq: None,
            ratio: 1.0,
            glide: 0.0,
            duty: 0.5,
            fm: [2.0, 2.0, 0.3],
            damp: 0.3,
            voices: 1,
            detune: 8.0,
            vibrato: [0.0, 0.0],
            delay: 0.0,
            attack: 0.002,
            decay: 0.1,
            sustain: 0.0,
            hold: 0.0,
            release: 0.05,
            volume: 0.3,
            filter: Filter::Low,
            cutoff: Ramp::One(9_000.0),
            ring: 0.0,
            pan: 0.0,
            say: "a".into(),
            size: 1.0,
            breath: 0.1,
            growl: 0.0,
        }
    }
}

impl Layer {
    /// How long it sounds, for a note held `hold` seconds.
    fn length(&self, hold: Option<f32>) -> f32 {
        let body = self.attack + self.decay;
        let hold = match hold {
            Some(h) if self.sustain > 0.0 => (h - body).max(0.0),
            _ => self.hold,
        };
        body + hold + if self.sustain > 0.0 { self.release } else { 0.0 }
    }

    fn envelope(&self, t: f32, hold: Option<f32>) -> f32 {
        if t < self.attack {
            return t / self.attack.max(1e-5);
        }
        let t1 = t - self.attack;
        // An ear hears an even fall as one that slows down: down to a thousandth, or to sustain.
        let fall = (-5.5 * t1 / self.decay.max(1e-4)).exp();
        let body = self.sustain + (1.0 - self.sustain) * fall;
        if self.sustain <= 0.0 {
            // (The very end is brought to silence, so nothing clicks.)
            return body * ((self.decay + self.hold - t1) / 0.01).clamp(0.0, 1.0);
        }
        let end = self.length(hold) - self.attack - self.release;
        if t1 < end {
            body
        } else {
            body * (-4.5 * (t1 - end) / self.release.max(1e-4)).exp() * (1.0 - (t1 - end) / self.release.max(1e-4)).max(0.0)
        }
    }
}

/// A sound being rendered, a stretch at a time (`more`).
pub struct Render {
    layers: Vec<Layer>,
    note: f32,
    hold: Option<f32>,
    seed: u32,
    layer: usize,
    /// (State of the layer going on.)
    phase: [f32; 5],
    bend: f32,
    svf: [f32; 2],
    noise: u32,
    string: Vec<f32>,
    throat: Throat,
    say: Vec<(f32, u8)>,
    at: usize,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

fn noise(s: &mut u32) -> f32 {
    *s ^= *s << 13;
    *s ^= *s >> 17;
    *s ^= *s << 5;
    (*s as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// Takes the corner off a saw's or square's jump, which would whistle otherwise (polyBLEP).
pub(crate) fn corner(phase: f32, step: f32) -> f32 {
    if phase < step {
        let t = phase / step;
        t + t - t * t - 1.0
    } else if phase > 1.0 - step {
        let t = (phase - 1.0) / step;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

impl Render {
    /// `note`: the pitch (Hz) of layers with none of their own, and a factor on the others'
    /// (1 plays them as written). `hold`: how long a note is held.
    pub fn new(layers: &[Layer], note: f32, factor: f32, hold: Option<f32>, seed: u32) -> Self {
        let mut layers: Vec<Layer> = layers.to_vec();
        for l in &mut layers {
            if let Some(f) = &mut l.freq {
                let (a, b) = f.ends();
                *f = Ramp::Two([a * factor, b * factor]);
            }
            let (a, b) = l.cutoff.ends();
            // (Brightness follows the pitch a little.)
            let bright = factor.sqrt();
            l.cutoff = Ramp::Two([a * bright, b * bright]);
        }
        let secs = layers.iter().map(|l| l.delay + l.length(hold)).fold(0.0, f32::max);
        let n = (secs * RATE) as usize + 1;
        let (left, right) = (vec![0.0; n], vec![0.0; n]);
        let mut r = Self {
            layers,
            note: note * factor,
            hold,
            seed: seed | 1,
            layer: 0,
            phase: [0.0; 5],
            bend: 0.0,
            svf: [0.0; 2],
            noise: 1,
            string: Vec::new(),
            throat: Throat::default(),
            say: Vec::new(),
            at: 0,
            left,
            right,
        };
        r.begin();
        r
    }

    /// Sets the state for the layer to come.
    fn begin(&mut self) {
        let Some(l) = self.layers.get(self.layer) else { return };
        self.noise = self.seed.wrapping_mul(0x9e37_79b9).wrapping_add(self.layer as u32 * 7919) | 1;
        self.svf = [0.0; 2];
        self.bend = 0.0;
        self.at = 0;
        let mut n = self.noise;
        // Copies side by side start apart, or they would begin as one loud click.
        self.phase = std::array::from_fn(|i| if i == 0 || l.voices < 2 { 0.0 } else { noise(&mut n) * 0.5 + 0.5 });
        if l.wave == Wave::Pluck {
            let f = l.freq.map_or(self.note * l.ratio, |f| f.at(0.0)).max(30.0);
            let len = (RATE / f).round().max(2.0) as usize;
            // The pluck: noise, softened, with no lean to either side.
            let mut s: Vec<f32> = (0..len).map(|_| noise(&mut n)).collect();
            for _ in 0..2 {
                let first = s[0];
                for i in 0..len {
                    s[i] = (s[i] + if i + 1 < len { s[i + 1] } else { first }) * 0.5;
                }
            }
            let mean = s.iter().sum::<f32>() / len as f32;
            s.iter_mut().for_each(|v| *v = (*v - mean) * 1.8);
            self.string = s;
        }
        if l.wave == Wave::Voice {
            (self.throat, self.say) = (Throat::default(), spelled(&l.say));
        }
        self.noise = n;
    }

    pub fn done(&self) -> bool {
        self.layer >= self.layers.len()
    }

    /// Renders up to `budget` samples of a layer; returns how many it used.
    pub fn more(&mut self, budget: usize) -> usize {
        let Some(l) = self.layers.get(self.layer).cloned() else { return 0 };
        let dt = 1.0 / RATE;
        let secs = l.length(self.hold);
        let total = (secs * RATE) as usize;
        let start = (l.delay * RATE) as usize;
        let glide = if l.glide > 0.0 { l.glide } else { secs };
        let (gl, gr) = {
            let a = (l.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
            (a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2)
        };
        let voices = l.voices.clamp(1, 5) as usize;
        let spread: Vec<f32> = (0..voices)
            .map(|v| {
                let side = if voices == 1 { 0.0 } else { v as f32 / (voices - 1) as f32 * 2.0 - 1.0 };
                (side * l.detune / 1200.0).exp2()
            })
            .collect();
        let n = budget.min(total - self.at.min(total));
        let mut freq = 0.0;
        let (mut g, mut q) = (0.0, 0.0);
        for i in self.at..self.at + n {
            let t = i as f32 * dt;
            if i == self.at || i % 16 == 0 {
                freq = l.freq.map_or(self.note * l.ratio, |f| f.at(t / glide));
                if l.vibrato[1] != 0.0 {
                    let on = (t / 0.3).min(1.0);
                    freq *= ((t * l.vibrato[0] * std::f32::consts::TAU).sin() * l.vibrato[1] * on / 1200.0).exp2();
                }
                let cut = l.cutoff.at(t / secs.max(1e-3)).min(RATE * 0.45);
                if l.wave == Wave::Voice {
                    self.throat.shape(&self.say, t / secs.max(1e-3), l.size, l.breath);
                }
                g = (std::f32::consts::PI * cut / RATE).tan();
                q = 2.0 - 1.9 * l.ring.clamp(0.0, 1.0);
            }
            let step = freq * dt;
            let mut raw = 0.0;
            match l.wave {
                Wave::Noise => raw = noise(&mut self.noise),
                Wave::Voice => raw = self.throat.next(step, l.growl, noise(&mut self.noise)),
                Wave::Pluck => {
                    let len = self.string.len();
                    let k = i % len;
                    raw = self.string[k];
                    let next = self.string[(k + 1) % len];
                    // Averaging neighbours is what a string's own stiffness does to it.
                    let soft = 0.5 + 0.49 * (1.0 - l.damp.clamp(0.0, 1.0));
                    let keep = 0.5f32.powf(1.0 / (len as f32 * (0.2 + 60.0 * (1.0 - l.damp).powi(3))));
                    self.string[k] = (raw * soft + next * (1.0 - soft)) * keep;
                }
                _ => {
                    for (v, d) in spread.iter().enumerate() {
                        let step = step * d;
                        let ph = &mut self.phase[v];
                        *ph = (*ph + step).fract();
                        let ph = *ph;
                        raw += match l.wave {
                            Wave::Sine => (ph * std::f32::consts::TAU).sin(),
                            Wave::Triangle => 1.0 - 4.0 * (ph - 0.5).abs(),
                            Wave::Saw => ph * 2.0 - 1.0 - corner(ph, step),
                            Wave::Square => {
                                let high = if ph < l.duty { 1.0 } else { -1.0 };
                                high + corner(ph, step) - corner((ph + 1.0 - l.duty).fract(), step)
                            }
                            _ => {
                                let depth = l.fm[1] * (-t / l.fm[2].max(1e-3)).exp();
                                if v == 0 {
                                    self.bend = (self.bend + step * l.fm[0]).fract();
                                }
                                ((ph * std::f32::consts::TAU) + depth * (self.bend * std::f32::consts::TAU).sin()).sin()
                            }
                        };
                    }
                    raw /= (voices as f32).sqrt();
                }
            }
            // A state variable filter (Zavalishin's): low, band and high from one step.
            let [s1, s2] = self.svf;
            let hp = (raw - (q + g) * s1 - s2) / (1.0 + g * (g + q));
            let bp = g * hp + s1;
            let lp = g * bp + s2;
            self.svf = [g * hp + bp, g * bp + lp];
            let out = match l.filter {
                Filter::Low => lp,
                Filter::Band => bp * q.max(0.5),
                Filter::High => hp,
            };
            let s = out * l.envelope(t, self.hold) * l.volume;
            if let Some(o) = self.left.get_mut(start + i) {
                *o += s * gl;
                self.right[start + i] += s * gr;
            }
        }
        self.at += n;
        if self.at >= total {
            self.layer += 1;
            self.begin();
        }
        n.max(1)
    }

    /// Renders it all.
    pub fn all(mut self) -> (Vec<f32>, Vec<f32>) {
        while !self.done() {
            self.more(1 << 20);
        }
        (self.left, self.right)
    }
}
