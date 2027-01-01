//! A voice made of text alone: the buzz and breath of a throat through the resonances of its vowels. A layer with
//! `wave = "voice"` says what `say` spells ("ua", "hem"). A line of any language becomes a murmur with its own
//! rhythm and melody (`syllables`, `Mixer::speak`): nobody makes out words, everybody hears somebody talk.

use crate::bank::Sound;
use crate::synth::{RATE, Ramp, Wave, corner};

/// The first four resonances (Hz) of a grown man's mouth as it says a letter; None: as its neighbour has it.
fn mouth(c: u8) -> Option<[f32; 4]> {
    Some(match c {
        b'a' => [730.0, 1090.0, 2440.0, 3400.0],
        b'e' => [530.0, 1840.0, 2480.0, 3500.0],
        b'i' | b'y' => [280.0, 2250.0, 2900.0, 3600.0],
        b'o' => [500.0, 850.0, 2400.0, 3300.0],
        b'u' | b'w' => [310.0, 870.0, 2240.0, 3200.0],
        b'm' => [250.0, 1000.0, 2200.0, 3000.0],
        b'n' => [270.0, 1500.0, 2400.0, 3200.0],
        b'l' | b'r' => [380.0, 1250.0, 2500.0, 3300.0],
        _ => return None,
    })
}

fn vowel(c: u8) -> bool {
    matches!(c, b'a' | b'e' | b'i' | b'o' | b'u')
}

/// How a letter sounds `x` (0..1) of the way through it: the buzz, the breath through the mouth, the hiss at the
/// teeth; and how long it is against a vowel.
fn air(c: u8, x: f32) -> ([f32; 3], f32) {
    match c {
        b'a' | b'e' | b'i' | b'o' | b'u' => ([1.0, 1.0, 0.0], 1.0),
        b'y' | b'w' | b'l' | b'r' => ([0.65, 0.5, 0.0], 0.5),
        b'm' | b'n' => ([0.45, 0.0, 0.0], 0.55),
        b'h' => ([0.03, 3.5, 0.0], 0.5),
        b's' | b'z' => ([0.0, 0.0, 0.16], 0.6),
        b'f' | b'v' => ([0.0, 0.0, 0.07], 0.5),
        // Shut, then let go.
        b'b' | b'd' | b'g' | b'k' | b'p' | b't' => (if x < 0.6 { [0.0; 3] } else { [0.3, 1.0, 0.12] }, 0.45),
        _ => ([0.0; 3], 0.5),
    }
}

/// The letters of `say`, each with where it ends (0..1).
pub fn spelled(say: &str) -> Vec<(f32, u8)> {
    let letters: Vec<u8> = say.bytes().map(|b| b.to_ascii_lowercase()).collect();
    let all: f32 = letters.iter().map(|c| air(*c, 0.0).1).sum();
    let mut at = 0.0;
    letters
        .iter()
        .map(|c| {
            at += air(*c, 0.0).1 / all;
            (at, *c)
        })
        .collect()
}

/// One resonance (a two-pole filter as loud at its peak as what goes in).
#[derive(Clone, Copy, Default)]
struct Pole {
    y: [f32; 2],
    b: [f32; 2],
    gain: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Throat {
    phase: f32,
    /// Every other beat of the vocal folds (a growl limps).
    odd: bool,
    off: f32,
    poles: [Pole; 4],
    teeth: f32,
    now: [f32; 3],
    aim: [f32; 3],
}

impl Throat {
    /// Sets the mouth as it is `k` (0..1) of the way through what it says.
    pub fn shape(&mut self, say: &[(f32, u8)], k: f32, size: f32, breath: f32) {
        let i = say.iter().position(|(end, _)| k < *end).unwrap_or(say.len().saturating_sub(1));
        let Some(&(end, c)) = say.get(i) else { return };
        let start = if i == 0 { 0.0 } else { say[i - 1].0 };
        let x = ((k - start) / (end - start).max(1e-4)).clamp(0.0, 1.0);
        let at = |i: usize| -> [f32; 4] {
            let after = say[i..].iter().find_map(|(_, c)| mouth(*c));
            after.or_else(|| say[..i].iter().rev().find_map(|(_, c)| mouth(*c))).unwrap_or([500.0, 1500.0, 2500.0, 3500.0])
        };
        // (From one letter to the next it goes smoothly: half way at the border.)
        let own = at(i);
        let (to, w) = match x {
            x if x > 0.6 && i + 1 < say.len() => (at(i + 1), (x - 0.6) / 0.4 * 0.5),
            x if x < 0.4 && i > 0 => (at(i - 1), (0.4 - x) / 0.4 * 0.5),
            _ => (own, 0.0),
        };
        for (n, p) in self.poles.iter_mut().enumerate() {
            let f = ((own[n] + (to[n] - own[n]) * w) / size.clamp(0.3, 4.0)).min(RATE * 0.45);
            let wide = [80.0, 100.0, 140.0, 220.0][n] * (1.0 + breath) / size.clamp(0.5, 2.0).sqrt();
            let r = (-std::f32::consts::PI * wide / RATE).exp();
            let a = std::f32::consts::TAU * f / RATE;
            p.b = [2.0 * r * a.cos(), -r * r];
            p.gain = (1.0 - r) * (1.0 - 2.0 * r * (2.0 * a).cos() + r * r).sqrt();
        }
        let (mut aim, _) = air(c, x);
        aim[0] *= 1.0 - 0.6 * breath.clamp(0.0, 1.0);
        aim[1] *= breath.clamp(0.0, 1.0).max(if c == b'h' { 0.15 } else { 0.0 });
        self.aim = aim;
    }

    /// The next sample: `step` of a beat on, with a noise (-1..1).
    pub fn next(&mut self, step: f32, growl: f32, noise: f32) -> f32 {
        let growl = growl.clamp(0.0, 1.0);
        let step = step * (1.0 + self.off);
        self.phase += step;
        if self.phase >= 1.0 {
            // (No two beats are quite as long.)
            self.phase -= 1.0;
            self.odd = !self.odd;
            self.off = self.off * 0.5 + noise * (0.008 + 0.07 * growl);
        }
        for (now, aim) in self.now.iter_mut().zip(self.aim) {
            *now += (aim - *now) * 0.012;
        }
        let saw = self.phase * 2.0 - 1.0 - corner(self.phase, step);
        let limp = (self.phase + self.odd as u8 as f32) * std::f32::consts::PI;
        let buzz = -saw * self.now[0] * (1.0 - growl * 0.85 * (0.5 - 0.5 * limp.cos()));
        // (Breath comes as the folds open.)
        let blow = noise * (self.now[1] + growl * 0.25 * self.now[0]) * (1.3 - self.phase);
        let mut out = 0.0;
        for (i, p) in self.poles.iter_mut().enumerate() {
            let y = p.gain * (buzz + blow * 0.5) + p.b[0] * p.y[0] + p.b[1] * p.y[1];
            p.y = [y, p.y[0]];
            // (Next to each other they turn opposite ways, or there would be holes between them.)
            out += y * [1.0, -0.7, 0.45, -0.25][i];
        }
        self.teeth += (noise - self.teeth) * 0.45;
        out * 4.0 + (noise - self.teeth) * self.now[2]
    }
}

/// A piece of a line: what it spells, how high and how loud against the voice, how long (1 a usual syllable), and
/// how long after the one before it ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Syllable {
    pub say: String,
    pub pitch: f32,
    pub loud: f32,
    pub long: f32,
    pub after: f32,
}

/// The letter a character is heard as, of the few a throat here tells apart. None: a script whose characters stand
/// for whole syllables, or that is not taken apart here.
fn letter(c: char) -> Option<u8> {
    const RUSSIAN: &str = "абвгдеёжзийклмнопрстуфхцчшщъыьэюя";
    const HEARD: &[u8; 33] = b"abwkdeosziyklmnobrsdufhssss i eua";
    let plain = match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' | 'æ' => 'a',
        'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e',
        'ì'..='ï' | 'ī' | 'ı' => 'i',
        'ò'..='ö' | 'ø' | 'ō' | 'œ' => 'o',
        'ù'..='ü' | 'ū' => 'u',
        'ñ' => 'n',
        'ç' | 'ß' | 'ş' | 'š' => 's',
        'ý' | 'ÿ' => 'i',
        _ => c,
    };
    if let Some(i) = RUSSIAN.chars().position(|r| r == plain) {
        return Some(HEARD[i]);
    }
    Some(match plain {
        'b' | 'p' => b'b',
        'd' | 't' => b'd',
        'g' | 'k' | 'q' | 'c' => b'k',
        's' | 'z' | 'x' | 'j' => b's',
        'f' | 'v' => b'f',
        'a'..='z' => plain as u8,
        _ => return None,
    })
}

fn hash(text: &str, i: usize) -> f32 {
    let h = text
        .bytes()
        .fold(2_166_136_261u32 ^ (i as u32).wrapping_mul(0x9e37_79b9), |h, b| (h ^ b as u32).wrapping_mul(16_777_619));
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// A word's syllables: one consonant before a vowel, and a humming one after.
fn split(word: &[u8], out: &mut Vec<String>) {
    let first = out.len();
    let mut i = 0;
    while i < word.len() {
        let from = i;
        while i < word.len() && !vowel(word[i]) {
            i += 1;
        }
        if i == word.len() {
            if out.len() == first {
                out.push("en".into());
            }
            break;
        }
        let mut s = String::new();
        if i > from && word[i - 1] != b' ' {
            s.push(word[i - 1] as char);
        }
        s.push(word[i] as char);
        while i < word.len() && vowel(word[i]) {
            i += 1;
        }
        let next = word[i..].iter().position(|c| vowel(*c)).unwrap_or(word.len() - i);
        if let Some(c) = word.get(i).filter(|c| matches!(c, b'm' | b'n' | b'l' | b'r' | b's'))
            && (i + next == word.len() || next > 1)
        {
            s.push(*c as char);
            i += 1;
        }
        out.push(s);
    }
    // (A silent e.)
    if out.len() > first + 1 && word.ends_with(b"e") && out.last().is_some_and(|s| s.len() == 2) {
        out.pop();
    }
}

/// How a line is said. The same line is always said the same way.
pub fn syllables(text: &str) -> Vec<Syllable> {
    let mut out: Vec<Syllable> = Vec::new();
    let mut gap = 0.0f32;
    // Where the sentence began, and the word.
    let mut sentence = 0;
    let mut word: Vec<u8> = Vec::new();
    let end = |out: &mut Vec<Syllable>, word: &mut Vec<u8>, whole: Option<String>, gap: &mut f32| {
        let mut says = Vec::new();
        split(word, &mut says);
        word.clear();
        says.extend(whole);
        for (n, say) in says.into_iter().enumerate() {
            let i = out.len();
            let wander = hash(text, i) * 0.14 - 0.07;
            out.push(Syllable {
                say,
                pitch: 1.0 + wander + if n == 0 { 0.05 } else { 0.0 },
                loud: if n == 0 { 1.0 } else { 0.8 },
                long: 0.85 + 0.3 * hash(text, i + 1000),
                after: std::mem::take(gap),
            });
        }
    };
    // What ends a sentence bends its melody: down, or up to a question.
    let close = |out: &mut [Syllable], from: usize, mark: char| {
        let n = out.len() - from;
        for (i, s) in out[from..].iter_mut().enumerate() {
            s.pitch *= 1.06 - 0.12 * i as f32 / n.max(2) as f32;
            let last = n - 1 - i;
            match mark {
                '?' | '？' | '؟' if last < 2 => s.pitch *= [1.32, 1.14][last],
                '!' | '！' => {
                    s.loud *= 1.25;
                    s.pitch *= 1.1;
                }
                _ if last == 0 => s.pitch *= 0.88,
                _ => {}
            }
            if last == 0 {
                s.long *= 1.45;
            }
        }
    };
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            '.' | '!' | '?' | '…' | '。' | '！' | '？' | '؟' | '।' => {
                end(&mut out, &mut word, None, &mut gap);
                if out.len() > sentence {
                    close(&mut out, sentence, c);
                    sentence = out.len();
                }
                gap = 1.8;
            }
            ',' | ';' | ':' | '—' | '–' | '、' | '，' | '،' => {
                end(&mut out, &mut word, None, &mut gap);
                gap = gap.max(1.1);
            }
            c if !c.is_alphanumeric() && c != '\'' && c != '’' => {
                end(&mut out, &mut word, None, &mut gap);
                gap = gap.max(0.12);
            }
            c => match letter(c) {
                Some(l) => word.push(l),
                None if c.is_alphanumeric() => {
                    // A character that is a syllable, or taken for one.
                    let k = c as usize * 31 % 997;
                    let on = ["", "h", "s", "m", "n", "l", "k", "d", "b", "y"][k % 10];
                    let whole =
                        format!("{on}{}{}", ["a", "e", "i", "o", "u"][k / 10 % 5], if k.is_multiple_of(7) { "n" } else { "" });
                    end(&mut out, &mut word, Some(whole), &mut gap);
                }
                None => {}
            },
        }
    }
    end(&mut out, &mut word, None, &mut gap);
    if out.len() > sentence {
        close(&mut out, sentence, '.');
    }
    out
}

/// The sound of a voice saying one syllable, held as long as it is asked to be.
pub fn saying(s: &Sound, say: &str) -> Sound {
    let mut s = s.clone();
    for l in s.layers.iter_mut().filter(|l| l.wave == Wave::Voice) {
        l.say = say.into();
        (l.attack, l.decay, l.release) = (0.014, 0.05, 0.055);
        l.sustain = 0.85;
        // (Each syllable falls a little.)
        if let Some(f) = &mut l.freq {
            *f = Ramp::Two([f.at(0.0) * 1.04, f.at(0.0) * 0.95]);
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::{Layer, Render};

    /// How strong a tone is in what a throat says, by Goertzel's sum over a band.
    fn band(mono: &[f32], lo: f32, hi: f32) -> f32 {
        let mut all = 0.0;
        let mut f = lo;
        while f < hi {
            let (s, c) = (std::f32::consts::TAU * f / RATE).sin_cos();
            let (mut a, mut b) = (0.0f32, 0.0f32);
            for x in mono {
                (a, b) = (x + 2.0 * c * a - b, a);
            }
            all += ((a - b * c).powi(2) + (b * s).powi(2)) / (mono.len() as f32).powi(2);
            f += 20.0;
        }
        (all / ((hi - lo) / 20.0)).sqrt()
    }

    fn said(say: &str, size: f32) -> Vec<f32> {
        let freq = Some(Ramp::One(110.0));
        let l = Layer { wave: Wave::Voice, freq, say: say.into(), size, sustain: 1.0, hold: 0.4, ..Default::default() };
        Render::new(&[l], 440.0, 1.0, None, 7).all().0
    }

    /// Each vowel rings where a mouth has it, a larger throat lower; and nothing runs away.
    #[test]
    fn vowels_ring_where_a_mouth_has_them() {
        let (a, i, u) = (said("a", 1.0), said("i", 1.0), said("u", 1.0));
        for (v, name) in [(&a, "a"), (&i, "i"), (&u, "u")] {
            let peak = v.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!((0.05..1.0).contains(&peak) && v.iter().all(|x| x.is_finite()), "{name}: {peak}");
        }
        // "a" is strong about 730 and 1090 Hz, where "i" has nothing; "i" at 280 and 2250.
        assert!(band(&a, 650.0, 1150.0) > 4.0 * band(&i, 650.0, 1150.0));
        assert!(band(&i, 2100.0, 2400.0) > 2.0 * band(&i, 900.0, 1300.0));
        assert!(band(&u, 240.0, 400.0) > 2.0 * band(&a, 240.0, 400.0));
        let ogre = said("a", 1.6);
        assert!(band(&ogre, 400.0, 520.0) > 2.0 * band(&a, 400.0, 520.0), "lower");
    }

    #[test]
    fn a_line_of_any_language_is_syllables_with_a_melody() {
        let say = |t: &str| syllables(t).iter().map(|s| s.say.clone()).collect::<Vec<_>>();
        assert_eq!(say("Well met!"), ["wel", "me"]);
        assert_eq!(say("the gate"), ["he", "ka"]);
        for line in [
            "Добрый день, путник!",
            "\u{6b22}\u{8fce}\u{6765}\u{5230}\u{8fd9}\u{91cc}\u{3002}",
            "\u{0645}\u{0631}\u{062d}\u{0628}\u{0627}",
            "\u{0928}\u{092e}\u{0938}\u{094d}\u{0924}\u{0947}",
            "¿Qué tal, señor?",
        ] {
            let s = syllables(line);
            assert!((3..=20).contains(&s.len()), "{line}: {s:?}");
            assert!(s.iter().all(|s| spelled(&s.say).last().is_some_and(|l| l.0 > 0.99)), "{line}");
            assert!(s.iter().all(|s| (0.6..1.7).contains(&s.pitch)), "{line}: {s:?}");
            assert_eq!(syllables(line), s, "said the same way again");
        }
        // A question goes up at its end, a statement down.
        let end = |t: &str| syllables(t).last().unwrap().pitch;
        assert!(end("Will you help us now?") > 1.1 && end("You will help us now.") < 0.95);
        assert!(syllables("").is_empty() && syllables("*").is_empty() && syllables("?!").is_empty());
    }
}
