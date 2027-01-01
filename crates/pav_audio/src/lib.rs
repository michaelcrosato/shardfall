//! Sound, all of it made by the program: effects and instruments are text
//! (`sound/sounds.toml`), music is text (`sound/music.toml`), and a game brings its own the same
//! way. `synth` renders a sound, `music` reads the notation, `bank` holds both by name, `mixer`
//! plays them with a reverb and a limit, `events` says which sound a simulation event makes, and
//! `listen` shows an agent what it would hear. The mixer runs in the audio callback
//! ([`AudioOut`]) or offline; the game runs fine without a sound device.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use pav_core::SimEvent;

pub mod bank;
pub mod events;
pub mod listen;
pub mod mixer;
pub mod music;
pub mod synth;
pub mod voice;

pub use bank::Bank;
pub use events::Listener;
pub use mixer::{Mixer, Play, Space, Volumes};

/// What the mixer is told: by the game as it runs, or by a [`Score`].
#[derive(Clone, Debug)]
pub enum Cue {
    Play(String, Play),
    /// A line said in a voice.
    Speak(String, String, Play),
    Volumes(Volumes),
    Space(Space),
    Music(Option<String>),
    /// How intense the play is (0 calm .. 1): parts of the track come and go by it.
    Intensity(f32),
    Bank(Arc<Bank>),
}

impl Cue {
    /// A place's music and echo.
    pub fn air(a: &pav_core::frame::Ambience) -> [Cue; 3] {
        let space = Space { size: a.echo, wet: a.wet, ..Default::default() };
        [Cue::Space(space), Cue::Music(a.music.clone()), Cue::Intensity(a.intensity)]
    }

    /// What is heard of an event from `l`.
    pub fn event(ev: &SimEvent, l: &Listener) -> impl Iterator<Item = Cue> {
        events::plays(ev, l).into_iter().map(move |(name, p)| match ev {
            SimEvent::Speak { text, .. } => Cue::Speak(name, text.clone(), p),
            _ => Cue::Play(name, p),
        })
    }

    fn tell(self, m: &mut Mixer) {
        match self {
            Cue::Play(name, p) => m.play(&name, p),
            Cue::Speak(voice, text, p) => m.speak(&voice, &text, p),
            Cue::Volumes(v) => m.volumes = v,
            Cue::Space(s) => m.space = s,
            Cue::Music(name) => m.music(name.as_deref()),
            Cue::Intensity(v) => m.intensity(v),
            Cue::Bank(b) => m.set_bank(b),
        }
    }
}

/// What an offline render is told, each cue at its second, in order.
pub type Score = Vec<(f32, Cue)>;

/// Renders offline, to interleaved stereo.
pub fn render(bank: Arc<Bank>, score: Score, seconds: f32, rate: f32) -> Vec<f32> {
    let mut m = Mixer::new(bank, rate);
    let mut out = vec![0.0f32; (seconds * rate) as usize * 2];
    // The place first. (The first bar of its music gets ready before the clock runs.)
    let (place, score): (Score, Score) =
        score.into_iter().partition(|(t, c)| *t <= 0.0 && !matches!(c, Cue::Play(..) | Cue::Speak(..)));
    let music = place.iter().any(|(_, c)| matches!(c, Cue::Music(Some(_))));
    place.into_iter().for_each(|(_, c)| c.tell(&mut m));
    let mut quiet = vec![0.0; 1024];
    for _ in 0..if music { 4000 } else { 0 } {
        m.render(&mut quiet);
        if quiet.iter().any(|s| s.abs() > 1e-5) {
            break;
        }
    }
    let mut score = score.into_iter().peekable();
    for (i, block) in out.chunks_mut(512).enumerate() {
        let t = (i * 256) as f32 / rate;
        while let Some((_, c)) = score.next_if(|c| c.0 <= t) {
            c.tell(&mut m);
        }
        m.render(block);
    }
    out
}

/// Writes interleaved stereo f32 samples as a 16-bit PCM WAV file.
pub fn write_wav(path: &std::path::Path, samples: &[f32], sample_rate: u32) -> std::io::Result<()> {
    let data_len = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&2u16.to_le_bytes()); // stereo
    b.extend_from_slice(&sample_rate.to_le_bytes());
    b.extend_from_slice(&(sample_rate * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    if let Some(d) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(path, b)
}

/// Live output through the default sound device. What it is told goes to the audio callback;
/// saying the same thing again costs nothing.
pub struct AudioOut {
    _stream: cpal::Stream,
    tx: Sender<Cue>,
    said: std::cell::RefCell<(Volumes, Space, Option<String>, f32)>,
    pub sample_rate: u32,
    pub device: String,
}

impl AudioOut {
    pub fn start(bank: Arc<Bank>) -> anyhow::Result<Self> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or_else(|| anyhow::anyhow!("no sound output device"))?;
        let name = device.description().map(|d| d.to_string()).unwrap_or_else(|_| "default".into());
        let supported = device.default_output_config()?;
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.config();
        let rate = config.sample_rate as u32;
        let channels = config.channels as usize;
        let (tx, rx) = channel::<Cue>();
        let mixer = Mixer::new(bank, rate as f32);
        let stream = match format {
            cpal::SampleFormat::F32 => build::<f32>(&device, config, rx, mixer, channels)?,
            cpal::SampleFormat::I16 => build::<i16>(&device, config, rx, mixer, channels)?,
            cpal::SampleFormat::U16 => build::<u16>(&device, config, rx, mixer, channels)?,
            other => anyhow::bail!("unsupported sample format {other:?}"),
        };
        stream.play()?;
        let said = (Volumes::default(), Space::default(), None, 0.0);
        Ok(Self { _stream: stream, tx, said: said.into(), sample_rate: rate, device: name })
    }

    pub fn play_event(&self, ev: &SimEvent, l: &Listener) {
        Cue::event(ev, l).for_each(|c| drop(self.tx.send(c)));
    }

    /// Plays a sound of the bank (a menu's `tick.move`).
    pub fn play(&self, name: &str, p: Play) {
        let _ = self.tx.send(Cue::Play(name.into(), p));
    }

    pub fn volumes(&self, v: Volumes) {
        let mut said = self.said.borrow_mut();
        if said.0 != v {
            said.0 = v;
            let _ = self.tx.send(Cue::Volumes(v));
        }
    }

    pub fn space(&self, s: Space) {
        let mut said = self.said.borrow_mut();
        if said.1 != s {
            said.1 = s;
            let _ = self.tx.send(Cue::Space(s));
        }
    }

    /// The track from now on, and how intense the play is (0 calm .. 1).
    pub fn music(&self, name: Option<&str>, intensity: f32) {
        let mut said = self.said.borrow_mut();
        if said.2.as_deref() != name {
            said.2 = name.map(String::from);
            let _ = self.tx.send(Cue::Music(said.2.clone()));
        }
        if (said.3 - intensity).abs() > 0.02 {
            said.3 = intensity;
            let _ = self.tx.send(Cue::Intensity(intensity));
        }
    }

    /// Other sounds and music from now on (another game's: `Bank::of`).
    pub fn bank(&self, bank: Arc<Bank>) {
        self.said.borrow_mut().2 = None;
        let _ = self.tx.send(Cue::Music(None));
        let _ = self.tx.send(Cue::Bank(bank));
    }

    /// Starts output again. Browsers keep sound off until the page gets a click or key press,
    /// so the browser build calls this on the first input.
    pub fn resume(&self) {
        use cpal::traits::StreamTrait;
        let _ = self._stream.play();
    }
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    rx: Receiver<Cue>,
    mut mixer: Mixer,
    channels: usize,
) -> anyhow::Result<cpal::Stream>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    use cpal::traits::DeviceTrait;
    let mut buf: Vec<f32> = Vec::new();
    let stream = device.build_output_stream::<T, _, _>(
        config,
        move |data: &mut [T], _| {
            while let Ok(c) = rx.try_recv() {
                c.tell(&mut mixer);
            }
            let frames = data.len() / channels.max(1);
            buf.resize(frames * 2, 0.0);
            mixer.render(&mut buf);
            for (i, frame) in data.chunks_mut(channels.max(1)).enumerate() {
                for (c, s) in frame.iter_mut().enumerate() {
                    *s = T::from_sample(buf[i * 2 + c.min(1)]);
                }
            }
        },
        |e| log::warn!("audio stream error: {e}"),
        None,
    )?;
    Ok(stream)
}
