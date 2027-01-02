//! Music as text (sound/music.toml): a track is parts, a part is an instrument and its notes in
//! a notation like Tidal's and Strudel's. Bars are split by `|`, and what is in a bar shares it
//! evenly:
//!
//! - `D3 A3 F4 A3` four notes; `~` a rest; `_` holds the note before on (over a `|` too);
//! - `[D3 F3]` a group in one step's place; `D3,F3,A3` a chord; `D3*3` three in its place;
//! - `D3!` louder, `D3?` only half of the time (so a loop doesn't repeat itself);
//! - `@8` at the start of a bar: that bar is played eight times (`@8 ~` rests for eight bars).
//!
//! A part goes round by itself however many bars it has. `above` and `below` say at which
//! intensity (0 calm, 1 the thick of it) it is heard: a track plays all its parts all the time,
//! and a fight brings its drums in without a seam.

use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Track {
    pub bpm: f32,
    /// Beats in a bar.
    pub beats: f32,
    pub volume: f32,
    /// How much of it goes through the reverb.
    pub wet: f32,
    /// How late the second of each pair of eighths comes: 0 straight, 0.33 a triplet's swing.
    pub swing: f32,
    /// The tracks that are likely to come after it: they are made ready meanwhile.
    pub next: Vec<String>,
    #[serde(rename = "part")]
    pub parts: Vec<Part>,
}

impl Default for Track {
    fn default() -> Self {
        Self { bpm: 90.0, beats: 4.0, volume: 1.0, wet: 0.25, swing: 0.0, next: Vec::new(), parts: Vec::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Part {
    /// The instrument (a sound of the bank), for notes by name.
    pub sound: String,
    /// Or a sound for each word: `kit = { k = "drum.kick", s = "drum.snare" }`.
    pub kit: BTreeMap<String, String>,
    pub notes: String,
    pub volume: f32,
    pub pan: f32,
    /// Octaves up or down from what is written.
    pub octave: f32,
    /// How long a note is held: 1 to the next, 0.5 half of that.
    pub gate: f32,
    /// The intensity it comes in at, and goes out at (over a tenth either way).
    pub above: f32,
    pub below: f32,
    /// How much of it goes through the reverb, instead of the track's.
    pub wet: Option<f32>,
}

impl Default for Part {
    fn default() -> Self {
        Self {
            sound: String::new(),
            kit: BTreeMap::new(),
            notes: String::new(),
            volume: 0.5,
            pan: 0.0,
            octave: 0.0,
            gate: 1.0,
            above: 0.0,
            below: 2.0,
            wet: None,
        }
    }
}

impl Part {
    /// How loud it is at an intensity (0..1).
    pub fn heard(&self, intensity: f32) -> f32 {
        let up = if self.above <= 0.0 { 1.0 } else { ((intensity - self.above) / 0.1 + 1.0).clamp(0.0, 1.0) };
        let down = ((self.below - intensity) / 0.1 + 1.0).clamp(0.0, 1.0);
        up * down
    }
}

/// A note to play: when and for how long, in bars from the start of its bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub at: f32,
    pub len: f32,
    pub sound: String,
    /// Hz (0: the sound's own pitch, a drum's).
    pub freq: f32,
    pub loud: f32,
    /// How often it is played (0..1).
    pub chance: f32,
}

/// `D#3`, `Bb2`: Hz.
pub fn pitch(name: &str) -> Option<f32> {
    let mut c = name.chars();
    let base = match c.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = c.as_str();
    let (shift, octave) = match rest.chars().next()? {
        '#' => (1, &rest[1..]),
        'b' => (-1, &rest[1..]),
        _ => (0, rest),
    };
    let midi = 12 * (octave.parse::<i32>().ok()? + 1) + base + shift;
    Some(440.0 * ((midi as f32 - 69.0) / 12.0).exp2())
}

/// The bars of a part, or what is wrong with it.
pub fn bars(p: &Part) -> Result<Vec<Vec<Note>>, String> {
    let mut out: Vec<Vec<Note>> = Vec::new();
    for (n, text) in p.notes.trim().trim_matches('|').split('|').enumerate() {
        let mut text = text.trim();
        let mut times = 1;
        if let Some(rest) = text.strip_prefix('@') {
            let (count, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, "~"));
            times = count.parse().map_err(|_| format!("bar {}: '@{count}' is not a number of times", n + 1))?;
            text = after;
        }
        let spaced = text.replace('[', " [ ").replace(']', " ] ");
        let words: Vec<&str> = spaced.split_whitespace().collect();
        let mut notes = Vec::new();
        let mut at = 0;
        let steps = group(&words, &mut at).map_err(|e| format!("bar {}: {e}", n + 1))?;
        if at < words.len() {
            return Err(format!("bar {}: a ']' too many", n + 1));
        }
        let mut held = 0.0;
        place(p, &steps, 0.0, 1.0, &mut notes, &mut held).map_err(|e| format!("bar {}: {e}", n + 1))?;
        for _ in 0..times {
            // What the bar holds on is whatever still sounded as the one before ended.
            let bars_ago = out.iter().rev().take_while(|b| b.is_empty()).count();
            if held > 0.0
                && let Some(b) = out.iter_mut().rev().nth(bars_ago)
            {
                for n in b.iter_mut().filter(|n| (n.at + n.len - (bars_ago + 1) as f32).abs() < 0.001) {
                    n.len += held;
                }
            }
            out.push(notes.clone());
        }
    }
    Ok(out)
}

enum Step {
    Word(String),
    Group(Vec<Step>, usize),
}

fn group(words: &[&str], at: &mut usize) -> Result<Vec<Step>, String> {
    let mut out = Vec::new();
    while let Some(w) = words.get(*at) {
        match *w {
            "]" => return Ok(out),
            "[" => {
                *at += 1;
                let inner = group(words, at)?;
                if words.get(*at) != Some(&"]") {
                    return Err("a '[' with no ']'".into());
                }
                *at += 1;
                // (`[a b]*2`: the `*2` stands alone after the split.)
                let times = words.get(*at).and_then(|w| w.strip_prefix('*')).and_then(|t| t.parse().ok());
                if times.is_some() {
                    *at += 1;
                }
                out.push(Step::Group(inner, times.unwrap_or(1)));
            }
            w => {
                *at += 1;
                match w.split_once('*') {
                    Some((word, t)) if !word.is_empty() => {
                        let t = t.parse().map_err(|_| format!("'{w}': a whole number goes after '*'"))?;
                        out.push(Step::Group(vec![Step::Word(word.into())], t));
                    }
                    _ => out.push(Step::Word(w.into())),
                }
            }
        }
    }
    Ok(out)
}

fn place(p: &Part, steps: &[Step], from: f32, len: f32, out: &mut Vec<Note>, held: &mut f32) -> Result<(), String> {
    let each = len / steps.len().max(1) as f32;
    for (i, s) in steps.iter().enumerate() {
        let at = from + each * i as f32;
        match s {
            Step::Group(inner, times) => {
                let part = each / *times as f32;
                for k in 0..*times {
                    place(p, inner, at + part * k as f32, part, out, held)?;
                }
            }
            Step::Word(w) if w == "~" || w == "." => {}
            Step::Word(w) if w == "_" => {
                let last = out.last().map(|n: &Note| n.at);
                if last.is_none() && (at - *held).abs() < 0.001 {
                    *held += each;
                }
                for n in out.iter_mut().filter(|n| Some(n.at) == last) {
                    n.len += each;
                }
            }
            Step::Word(w) => {
                let loud = if w.contains('!') { 1.35 } else { 1.0 };
                let chance = if w.contains('?') { 0.5 } else { 1.0 };
                for name in w.replace(['!', '?'], "").split(',') {
                    let (sound, freq) = match p.kit.get(name) {
                        Some(s) => (s.clone(), 0.0),
                        None => match pitch(name).filter(|_| !p.sound.is_empty()) {
                            Some(f) => (p.sound.clone(), f * p.octave.exp2()),
                            None if p.sound.is_empty() => return Err(format!("'{name}' is not in the part's kit")),
                            None => return Err(format!("'{name}' is not a note (D3, F#4, Bb2), '~' or '_'")),
                        },
                    };
                    out.push(Note { at, len: each, sound, freq, loud, chance });
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(notes: &str) -> Vec<Vec<Note>> {
        bars(&Part { sound: "harp".into(), notes: notes.into(), ..Default::default() }).unwrap()
    }

    #[test]
    fn notes_share_their_bar() {
        let b = read("A4 ~ [C5 E5] A3,C4 | @2 A4 _ _ ~");
        assert_eq!(b.len(), 3);
        let at: Vec<(f32, f32)> = b[0].iter().map(|n| (n.at, n.len)).collect();
        assert_eq!(at, [(0.0, 0.25), (0.5, 0.125), (0.625, 0.125), (0.75, 0.25), (0.75, 0.25)]);
        assert!((b[0][0].freq - 440.0).abs() < 0.01);
        assert_eq!((b[1].len(), b[1][0].len), (1, 0.75));
        assert_eq!(b[1], b[2]);
        assert_eq!(read("A4*4")[0].len(), 4);
        assert_eq!(read("[A4 C5]*2 ~")[0].len(), 4);
        // Held over the bar lines, as far as the holds go on from one another.
        let b = read("A4,C5 | _ | _ ~ E5 _ | _ _ ~ ~ | ~ _");
        assert_eq!(b[0].iter().map(|n| n.len).collect::<Vec<_>>(), [2.25, 2.25]);
        assert_eq!((b[2].len(), b[2][0].len), (1, 1.0));
        assert!(b[4].is_empty());
    }

    #[test]
    fn mistakes_say_where() {
        let e = |notes: &str| bars(&Part { sound: "harp".into(), notes: notes.into(), ..Default::default() }).unwrap_err();
        assert_eq!(e("A4 | A4 H2"), "bar 2: 'H2' is not a note (D3, F#4, Bb2), '~' or '_'");
        assert_eq!(e("[A4 C5"), "bar 1: a '[' with no ']'");
        assert_eq!(e("A4 ]"), "bar 1: a ']' too many");
    }
}
