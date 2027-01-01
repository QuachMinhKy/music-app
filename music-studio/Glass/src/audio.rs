use rodio::{buffer::SamplesBuffer, Decoder, OutputStream, OutputStreamBuilder, Sink, Source};
use rustfft::{num_complex::Complex32, Fft, FftPlanner};
use std::{
    fs::File,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Sfx {
    Move,
    Select,
    Back,
}

pub fn synth_sfx(kind: Sfx, gain: f32) -> Vec<f32> {
    const RATE: f32 = 44100.;
    let dur = match kind {
        Sfx::Move => 0.024,
        Sfx::Select => 0.052,
        Sfx::Back => 0.038,
    };
    let total = (RATE * dur) as usize;
    let mut out = Vec::with_capacity(total);
    let mut phase = 0f32;
    let tau = std::f32::consts::TAU;
    for i in 0..total {
        let t = i as f32 / RATE;
        let rem = dur - t;
        let attack = (t / 0.0018).clamp(0., 1.);
        let attack_env = 0.5 - 0.5 * (std::f32::consts::PI * attack).cos();
        let tail_env = (rem / 0.0025).clamp(0., 1.);
        let (freq, decay, amp, overtone) = match kind {
            Sfx::Move => {
                let f = 920. - 210. * (t / dur);
                (f, (-t * 145.).exp(), 0.17, 0.22)
            }
            Sfx::Select => {
                if t < 0.022 {
                    (660., (-t * 65.).exp(), 0.18, 0.25)
                } else {
                    let t2 = t - 0.022;
                    let atk2 = (t2 / 0.0015).clamp(0., 1.);
                    (990., (-t2 * 78.).exp() * atk2, 0.20, 0.20)
                }
            }
            Sfx::Back => {
                let f = 760. - 240. * (t / dur);
                (f, (-t * 95.).exp(), 0.15, 0.15)
            }
        };
        phase = (phase + tau * freq / RATE).rem_euclid(tau);
        let wave = phase.sin() + overtone * (2. * phase).sin();
        let sample = wave * amp * gain * attack_env * decay * tail_env;
        out.push(sample.clamp(-1., 1.));
    }
    out
}
const N: usize = 2048;
type Window = Arc<Mutex<(u64, [f32; N])>>;

use std::sync::atomic::{AtomicUsize, Ordering};
fn gains(index: usize) -> [f32; 3] {
    index
        .checked_sub(1)
        .and_then(|i| crate::catalog::THEMES.get(i))
        .map_or([1.; 3], |t| t.gains)
}
// Two one-pole crossovers per channel. Smooth changes over a few milliseconds.
struct Tone {
    profile: Arc<AtomicUsize>,
    gain: [f32; 3],
    alpha: [f32; 2],
    state: Vec<[f32; 2]>,
}
impl Tone {
    fn new(profile: Arc<AtomicUsize>, rate: f32, channels: u16) -> Self {
        Self {
            gain: gains(profile.load(Ordering::Relaxed)),
            profile,
            alpha: [180., 3600.].map(|f| 1. - (-std::f32::consts::TAU * f / rate).exp()),
            state: vec![[0.; 2]; channels as usize],
        }
    }
    fn process(&mut self, x: f32, ch: u16) -> f32 {
        if ch == 0 {
            for (g, target) in self
                .gain
                .iter_mut()
                .zip(gains(self.profile.load(Ordering::Relaxed)))
            {
                *g += 0.003 * (target - *g);
                if (target - *g).abs() < 0.00002 {
                    *g = target
                }
            }
        }
        let [lo, mid] = &mut self.state[ch as usize];
        *lo += self.alpha[0] * (x - *lo);
        *mid += self.alpha[1] * (x - *mid);
        let [l, m, h] = self.gain;
        if self.gain == [1.; 3] {
            x
        } else {
            (x * h + *mid * (m - h) + *lo * (l - m)).clamp(-1., 1.)
        }
    }
}
struct Tap<S> {
    tone: Tone,
    inner: S,
    channel: u16,
    index: usize,
    block: [f32; N],
    window: Window,
}
impl<S: Source> Iterator for Tap<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let v = self.inner.next()?;
        let v = self.tone.process(v, self.channel);
        self.block[self.index] += v / self.channels() as f32;
        self.channel += 1;
        if self.channel >= self.channels() {
            self.channel = 0;
            self.index += 1;
            if self.index == N {
                if let Ok(mut w) = self.window.try_lock() {
                    w.0 += 1;
                    w.1 = self.block
                }
                self.block.fill(0.);
                self.index = 0;
            }
        }
        Some(v)
    }
}
impl<S: Source> Source for Tap<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }
    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }
    fn channels(&self) -> u16 {
        self.inner.channels()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.inner.try_seek(pos)?;
        self.index = 0;
        self.channel = 0;
        self.tone.state.fill([0.; 2]);
        self.block.fill(0.);
        *self.window.lock().unwrap() = (0, [0.; N]);
        Ok(())
    }
}
pub struct Audio {
    pub sink: Option<Sink>,
    profile: Arc<AtomicUsize>,
    stream: Option<OutputStream>,
    window: Window,
    fft: Arc<dyn Fft<f32>>,
    rate: f32,
    last_move_sfx: Option<Instant>,
}
impl Audio {
    pub fn new() -> Self {
        Self {
            profile: Arc::default(),
            sink: None,
            stream: None,
            window: Arc::new(Mutex::new((0, [0.; N]))),
            rate: 44100.,
            fft: FftPlanner::new().plan_fft_forward(N),
            last_move_sfx: None,
        }
    }
    pub fn set_theme(&self, i: usize) {
        self.profile.store(i, Ordering::Relaxed)
    }
    pub fn sfx(&mut self, kind: Sfx, gain: f32) {
        if cfg!(test) || gain <= 0.001 {
            return;
        }
        if kind == Sfx::Move {
            let now = Instant::now();
            if self
                .last_move_sfx
                .is_some_and(|t| now.duration_since(t) < Duration::from_millis(18))
            {
                return;
            }
            self.last_move_sfx = Some(now);
        }
        if self.stream.is_none() {
            let Ok(stream) = OutputStreamBuilder::open_default_stream() else {
                return;
            };
            self.stream = Some(stream);
        }
        if let Some(stream) = &self.stream {
            let samples = synth_sfx(kind, gain);
            stream.mixer().add(SamplesBuffer::new(1, 44100, samples));
        }
    }
    pub fn play(
        &mut self,
        p: &Path,
        volume: f32,
    ) -> Result<Option<f32>, Box<dyn std::error::Error>> {
        let source = Decoder::try_from(File::open(p)?)?;
        let dur = source.total_duration().map(|t| t.as_secs_f32());
        if self.stream.is_none() {
            self.stream = Some(OutputStreamBuilder::open_default_stream()?)
        }
        let sink = Sink::connect_new(self.stream.as_ref().unwrap().mixer());
        sink.set_volume(volume);
        self.window = Arc::new(Mutex::new((0, [0.; N])));
        self.rate = source.sample_rate() as f32;
        sink.append(Tap {
            tone: Tone::new(self.profile.clone(), self.rate, source.channels()),
            inner: source,
            channel: 0,
            index: 0,
            block: [0.; N],
            window: self.window.clone(),
        });
        self.sink = Some(sink);
        Ok(dur)
    }

    // Do FFT work on the display thread, once per new audio block.
    pub fn analyze(&self, last: u64) -> Option<Features> {
        let (seq, pcm) = {
            let guard = self.window.lock().ok()?;
            if guard.0 == 0 || guard.0 == last {
                return None;
            }
            *guard
        };
        let mut spectrum = [Complex32::default(); N];
        let mut sum = 0.;
        for (i, v) in pcm.iter().enumerate() {
            sum += v * v;
            spectrum[i].re = v * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos());
        }
        self.fft.process(&mut spectrum);
        let mut low = 0.;
        let mut attack = 0.;
        let mut bars = [0f32; 32];
        let mut best_bin = 0usize;
        let mut best_mag = 0f32;
        for (i, z) in spectrum[1..=N / 2].iter().enumerate() {
            let bin = i + 1;
            let hz = bin as f32 * self.rate / N as f32;
            let power = z.norm_sqr();
            if (35.0..=160.).contains(&hz) {
                low += power
            }
            if (160.0..=4200.).contains(&hz) {
                attack += power
            }
            if (115.0..=920.0).contains(&hz) && bin > 1 && bin < N / 2 {
                let mag = power.sqrt();
                if mag > best_mag {
                    best_mag = mag;
                    best_bin = bin;
                }
            }
        }
        let level = (sum / N as f32).sqrt();
        let midi_pitch = if level > 0.022 && best_bin > 1 && best_mag > 2.2 {
            let m0 = spectrum[best_bin - 1].norm();
            let m1 = best_mag;
            let m2 = spectrum[best_bin + 1].norm();
            let denom = m0 - 2. * m1 + m2;
            let delta = if denom.abs() > 1e-5 {
                (0.5 * (m0 - m2) / denom).clamp(-0.5, 0.5)
            } else {
                0.
            };
            let hz = (best_bin as f32 + delta) * self.rate / N as f32;
            let midi = (69. + 12. * (hz / 440.).log2()).round() as i32;
            (36..=96).contains(&midi).then_some(midi as u8)
        } else {
            None
        };
        let mut first = 1;
        for (i, bar) in bars.iter_mut().enumerate() {
            let end = ((N as f32 / 2.).powf((i + 1) as f32 / 32.) as usize)
                .max(first + 1)
                .min(N / 2 + 1);
            let peak = spectrum[first..end]
                .iter()
                .map(|v| v.norm())
                .fold(0., f32::max);
            *bar = (peak.ln_1p() / 5.).min(1.);
            first = end;
        }
        let rms = |v: f32| (v * 2. / 0.375).sqrt() / N as f32;
        Some(Features {
            seq,
            bars,
            midi_pitch,
            level,
            low: rms(low),
            attack: rms(attack),
        })
    }
}

#[derive(Default, Clone)]
pub struct Features {
    pub seq: u64,
    pub bars: [f32; 32],
    pub midi_pitch: Option<u8>,
    level: f32,
    low: f32,
    attack: f32,
}

#[derive(Default)]
pub struct Reaction {
    pub seq: u64,
    pub energy: f32,
    pub bass: f32,
    pub drift: f32,
    pub border_advance: f32,
    pub hit: Option<f32>,
    mean: f32,
    low: f32,
    attack: f32,
    flux: f32,
    last: f32,
    started: f32,
}
impl Reaction {
    pub fn update(&mut self, now: f32, frame: &Features) {
        if self.seq == frame.seq {
            return;
        }
        let dt = (now - self.last).clamp(0.001, 0.15);
        if self.seq == 0 {
            self.started = now;
            self.mean = frame.level;
            self.low = frame.low;
            self.attack = frame.attack;
        }
        // Positive bass and mid-band changes distinguish drum attacks from sustained notes.
        let flux = (frame.low - self.low).max(0.) + 0.55 * (frame.attack - self.attack).max(0.);
        let transient =
            flux > 0.022 + 2.3 * self.flux && frame.level > 0.035 && now - self.started > 0.18;
        if transient && self.hit.is_none_or(|t| now - t > 0.24) {
            self.hit = Some(now);
        }
        self.flux += (flux - self.flux) * (1. - (-dt / 0.55).exp());
        self.mean += (frame.level - self.mean) * (1. - (-dt / 2.).exp());
        let smooth =
            |v: f32, x: f32| v + (x - v) * (1. - (-dt / if x > v { 0.035 } else { 0.19 }).exp());
        self.bass = smooth(self.bass, (frame.low / (0.065 + self.mean * 0.7)).min(1.));
        self.energy = smooth(
            self.energy,
            (frame.level / (0.10 + self.mean * 0.9)).min(1.),
        );
        self.low = frame.low;
        self.drift += dt * (3.6 * self.energy.powi(2) + 2.2 * self.bass.powi(2));
        // Integrate speed rather than multiplying elapsed time by a varying gain.
        self.border_advance += dt * 1.85 * self.bass.powi(2);
        self.attack = frame.attack;
        self.seq = frame.seq;
        self.last = now;
    }
    #[cfg(test)]
    pub fn shift(&self, now: f32) -> isize {
        match self.hit {
            Some(t) if (0.0..0.115).contains(&(now - t)) => -1,
            _ => 0,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tone_switch_is_smooth_and_channels_are_independent() {
        let id = Arc::new(AtomicUsize::new(0));
        let mut tone = Tone::new(id.clone(), 44100., 2);
        assert_eq!(tone.process(0.8, 0), 0.8);
        id.store(8, Ordering::Relaxed);
        assert!((tone.process(0.8, 0) - 0.8).abs() < 0.01);
        for _ in 0..4000 {
            assert_eq!(tone.process(0., 1), 0.);
            tone.process(0.8, 0);
        }
        assert!((tone.process(0.8, 0) - 0.52).abs() < 0.001);
        id.store(0, Ordering::Relaxed);
        for _ in 0..4000 {
            tone.process(0.8, 0);
        }
        assert_eq!(tone.process(0.8, 0), 0.8);
    }
    #[test]
    fn pcm_bands() {
        let mut audio = Audio::new();
        for rate in [44100., 48000.] {
            audio.rate = rate;
            for (seq, hz) in [(1, 0.), (2, 86.), (3, 2000.)] {
                *audio.window.lock().unwrap() = (
                    seq,
                    std::array::from_fn(|i| {
                        (std::f32::consts::TAU * i as f32 * hz / rate).sin() * 0.3
                    }),
                );
                let f = audio.analyze(0).unwrap();
                assert!(audio.analyze(seq).is_none());
                if hz == 0. {
                    assert_eq!(f.bars, [0.; 32])
                } else {
                    assert!(f.bars.iter().any(|v| *v > 0.8));
                    assert_eq!(f.low > 0.1, hz < 160.);
                }
            }
        }
    }
    #[test]
    fn attack_and_decay() {
        let mut r = Reaction::default();
        let mut f = Features {
            seq: 1,
            ..Default::default()
        };
        r.update(0., &f);
        f.level = 0.23;
        f.low = 0.18;
        f.seq = 2;
        r.update(0.5, &f);
        assert_eq!(r.shift(0.51), -1);
        assert!(r.drift > 0.);
        assert!(r.border_advance > 0.);
        f.seq = 3;
        r.update(1., &f);
        assert_eq!(r.shift(1.), 0);
        assert_eq!(r.hit, Some(0.5));
        for i in 4..20 {
            r.update(
                i as f32,
                &Features {
                    seq: i,
                    ..Default::default()
                },
            )
        }
        assert!(r.energy < 0.001 && r.bass < 0.001);
    }
    #[test]
    fn sfx_waveforms_are_clean_and_pop_free() {
        for kind in [Sfx::Move, Sfx::Select, Sfx::Back] {
            let pcm = synth_sfx(kind, 1.0);
            assert!(pcm.len() > 500);
            assert_eq!(pcm[0], 0.0);
            assert!(pcm.last().unwrap().abs() < 0.01);
            assert!(pcm
                .iter()
                .all(|v| v.is_finite() && (-1.0..=1.0).contains(v)));
            assert!(pcm.iter().any(|v| v.abs() > 0.05));
        }
    }
}
