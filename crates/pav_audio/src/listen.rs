//! Hearing for an agent: how loud a stretch of sound is, where it sits, and a picture of it.

/// What a stretch of interleaved stereo sounds like, in numbers.
#[derive(Clone, Copy, Debug, Default)]
pub struct Heard {
    /// The highest sample (1 is full scale), and the loudness of its loudest 50 ms and of all of
    /// it (dB below full scale).
    pub peak: f32,
    pub loudest_db: f32,
    pub mean_db: f32,
    /// Where the weight of it lies: the middle of its spectrum (Hz), and its share below 150 Hz
    /// and above 4 kHz.
    pub centre_hz: f32,
    pub low: f32,
    pub high: f32,
    /// Seconds until it has fallen 40 dB under its loudest.
    pub length: f32,
    /// How different left and right are (0 one voice, 1 two).
    pub width: f32,
}

const N: usize = 1024;

/// The strength of each band from 0 Hz to half the rate, over one window (a Hann window).
fn spectrum(mono: &[f32]) -> Vec<f32> {
    let mut re: Vec<f32> = (0..N)
        .map(|i| {
            let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos();
            mono.get(i).copied().unwrap_or(0.0) * w
        })
        .collect();
    let mut im = vec![0.0f32; N];
    // The radix-2 transform, in place.
    let bits = N.trailing_zeros();
    for i in 0..N {
        let j = (i as u32).reverse_bits() as usize >> (32 - bits);
        if i < j {
            re.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= N {
        let a = -std::f32::consts::TAU / len as f32;
        for start in (0..N).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (a * k as f32).sin_cos();
                let (i, j) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[j] * c - im[j] * s, re[j] * s + im[j] * c);
                (re[j], im[j]) = (re[i] - tr, im[i] - ti);
                (re[i], im[i]) = (re[i] + tr, im[i] + ti);
            }
        }
        len *= 2;
    }
    (0..N / 2).map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt() * 4.0 / N as f32).collect()
}

fn db(v: f32) -> f32 {
    20.0 * v.max(1e-6).log10()
}

pub fn measure(stereo: &[f32], rate: f32) -> Heard {
    let mono: Vec<f32> = stereo.chunks(2).map(|f| (f[0] + f[f.len() - 1]) * 0.5).collect();
    let rms = |s: &[f32]| (s.iter().map(|v| v * v).sum::<f32>() / s.len().max(1) as f32).sqrt();
    let win = (rate * 0.05) as usize;
    let levels: Vec<f32> = mono.chunks(win).map(rms).collect();
    let loudest = levels.iter().copied().fold(0.0, f32::max);
    let last = levels.iter().rposition(|l| *l > loudest * 0.01).unwrap_or(0);
    let (mut sum, mut weight, mut low, mut high) = (0.0, 0.0, 0.0, 0.0);
    for w in mono.chunks(N) {
        for (i, m) in spectrum(w).iter().enumerate() {
            let hz = i as f32 * rate / N as f32;
            let p = m * m;
            sum += p;
            weight += p * hz;
            low += if hz < 150.0 { p } else { 0.0 };
            high += if hz > 4000.0 { p } else { 0.0 };
        }
    }
    let side = rms(&stereo.chunks(2).map(|f| (f[0] - f[f.len() - 1]) * 0.5).collect::<Vec<_>>());
    Heard {
        peak: stereo.iter().fold(0.0, |m, s| m.max(s.abs())),
        loudest_db: db(loudest),
        mean_db: db(rms(&mono)),
        centre_hz: weight / sum.max(1e-12),
        low: low / sum.max(1e-12),
        high: high / sum.max(1e-12),
        length: (last + 1) as f32 * 0.05,
        width: side / (rms(&mono) + side).max(1e-6),
    }
}

/// A picture of it, `w` x `h` RGB: time across, pitch up (40 Hz to 12 kHz, an octave a step),
/// brighter is louder; the loudness runs along the bottom.
pub fn picture(stereo: &[f32], rate: f32, w: usize, h: usize) -> Vec<u8> {
    let mono: Vec<f32> = stereo.chunks(2).map(|f| (f[0] + f[f.len() - 1]) * 0.5).collect();
    let mut out = vec![0u8; w * h * 3];
    let foot = h / 6;
    let top = h - foot;
    let step = mono.len() as f32 / w as f32;
    for x in 0..w {
        let at = (x as f32 * step) as usize;
        let from = at.saturating_sub(N / 2);
        let s = spectrum(&mono[from..mono.len().min(from + N)]);
        for y in 0..top {
            let hz = 40.0 * 300.0f32.powf(1.0 - y as f32 / top as f32);
            let bin = hz * N as f32 / rate;
            let i = (bin as usize).min(s.len() - 2);
            let v = s[i] + (s[i + 1] - s[i]) * bin.fract();
            // From -80 dB (black) to -20 (white): blue, violet, orange, white.
            let k = ((db(v) + 80.0) / 60.0).clamp(0.0, 1.0);
            let c = [
                (k * 2.2 - 0.5).clamp(0.0, 1.0),
                (k * 2.0 - 1.0).clamp(0.0, 1.0),
                (k * 1.6).min(1.0) * (1.0 - (k - 0.55).max(0.0) * 1.4).max(k * k),
            ];
            // A thin line at every A, from 55 Hz.
            let line = (hz / 55.0).log2();
            let mark = if (line - line.round()).abs() < 4.0 / top as f32 { 0.12 } else { 0.0 };
            for (n, c) in c.iter().enumerate() {
                out[(y * w + x) * 3 + n] = ((c + mark).min(1.0) * 255.0) as u8;
            }
        }
        let end = mono.len().min(at + step.max(1.0) as usize + 1);
        let peak = mono[at.min(end)..end].iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let tall = ((db(peak) + 60.0) / 60.0).clamp(0.0, 1.0) * foot as f32;
        for y in 0..tall as usize {
            let o = ((h - 1 - y) * w + x) * 3;
            out[o..o + 3].copy_from_slice(&[120, 200, 150]);
        }
    }
    out
}
