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

pub use bank::Bank;
pub use events::{Listener, play_event};
pub use mixer::{Mixer, Play, Space, Volumes};

/// What to play while rendering offline.
#[derive(Clone, Debug, Default)]
pub struct Score {
    /// (Time in seconds, event.)
    pub events: Vec<(f32, SimEvent)>,
    /// (Time in seconds, sound name.)
    pub sounds: Vec<(f32, String)>,
    pub music: Option<String>,
    pub intensity: f32,
    pub space: Space,
}

/// Renders offline, to interleaved stereo.
pub fn render(bank: Arc<Bank>, score: &Score, seconds: f32, rate: f32, l: &Listener) -> Vec<f32> {
    let mut m = Mixer::new(bank, rate);
    m.space = score.space;
    m.intensity(score.intensity);
    let mut out = vec![0.0f32; (seconds * rate) as usize * 2];
    if score.music.is_some() {
        // (Its first bar gets ready before the clock runs.)
        m.music(score.music.as_deref());
        let mut quiet = vec![0.0; 1024];
        for _ in 0..4000 {
            m.render(&mut quiet);
            if quiet.iter().any(|s| s.abs() > 1e-5) {
                break;
            }
        }
    }
    let (mut ev, mut so) = (score.events.iter().peekable(), score.sounds.iter().peekable());
    for (i, block) in out.chunks_mut(512).enumerate() {
        let t = (i * 256) as f32 / rate;
        while let Some((_, e)) = ev.next_if(|e| e.0 <= t) {
            play_event(&mut m, e, l);
        }
        while let Some((_, name)) = so.next_if(|e| e.0 <= t) {
            m.play(name, Play::default());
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

enum Cmd {
    Play(String, Play),
    Volumes(Volumes),
    Space(Space),
    Music(Option<String>),
    Intensity(f32),
    Bank(Arc<Bank>),
}

/// Live output through the default sound device. What it is told goes to the audio callback;
/// saying the same thing again costs nothing.
pub struct AudioOut {
    _stream: cpal::Stream,
    tx: Sender<Cmd>,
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
        let (tx, rx) = channel::<Cmd>();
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
        for (name, p) in events::plays(ev, l) {
            self.play(&name, p);
        }
    }

    /// Plays a sound of the bank (a menu's `tick.move`).
    pub fn play(&self, name: &str, p: Play) {
        let _ = self.tx.send(Cmd::Play(name.into(), p));
    }

    pub fn volumes(&self, v: Volumes) {
        let mut said = self.said.borrow_mut();
        if said.0 != v {
            said.0 = v;
            let _ = self.tx.send(Cmd::Volumes(v));
        }
    }

    pub fn space(&self, s: Space) {
        let mut said = self.said.borrow_mut();
        if said.1 != s {
            said.1 = s;
            let _ = self.tx.send(Cmd::Space(s));
        }
    }

    /// The track from now on, and how intense the play is (0 calm .. 1).
    pub fn music(&self, name: Option<&str>, intensity: f32) {
        let mut said = self.said.borrow_mut();
        if said.2.as_deref() != name {
            said.2 = name.map(String::from);
            let _ = self.tx.send(Cmd::Music(said.2.clone()));
        }
        if (said.3 - intensity).abs() > 0.02 {
            said.3 = intensity;
            let _ = self.tx.send(Cmd::Intensity(intensity));
        }
    }

    /// Other sounds and music from now on (another game's).
    pub fn bank(&self, bank: Arc<Bank>) {
        self.said.borrow_mut().2 = None;
        let _ = self.tx.send(Cmd::Music(None));
        let _ = self.tx.send(Cmd::Bank(bank));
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
    rx: Receiver<Cmd>,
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
                match c {
                    Cmd::Play(name, p) => mixer.play(&name, p),
                    Cmd::Volumes(v) => mixer.volumes = v,
                    Cmd::Space(s) => mixer.space = s,
                    Cmd::Music(m) => mixer.music(m.as_deref()),
                    Cmd::Intensity(v) => mixer.intensity(v),
                    Cmd::Bank(b) => mixer.set_bank(b),
                }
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
