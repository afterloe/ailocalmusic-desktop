use rodio::source::SeekError;
use rodio::{ChannelCount, SampleRate, Source};
use serde::Serialize;
use std::f32::consts::PI;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

pub const EQ_BANDS: [f32; 5] = [60.0, 230.0, 910.0, 3600.0, 14000.0];

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EqSettingsDto {
    pub enabled: bool,
    pub bands: Vec<f32>,
}

pub struct EqShared {
    enabled: AtomicBool,
    bands: [AtomicU32; 5],
    generation: AtomicU32,
}

impl EqShared {
    pub fn new(enabled: bool, bands: &[f32]) -> Self {
        let shared = Self {
            enabled: AtomicBool::new(enabled),
            bands: [
                AtomicU32::new(0),
                AtomicU32::new(0),
                AtomicU32::new(0),
                AtomicU32::new(0),
                AtomicU32::new(0),
            ],
            generation: AtomicU32::new(1),
        };
        shared.set(enabled, bands);
        shared
    }

    pub fn set(&self, enabled: bool, bands: &[f32]) {
        self.enabled.store(enabled, Ordering::Relaxed);
        for (index, value) in bands.iter().take(5).enumerate() {
            self.bands[index].store(value.clamp(-12.0, 12.0).to_bits(), Ordering::Relaxed);
        }
        if bands.len() < 5 {
            for band in self.bands.iter().skip(bands.len()) {
                band.store(0.0f32.to_bits(), Ordering::Relaxed);
            }
        }
        self.generation.fetch_add(1, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> EqSettingsDto {
        let bands = self
            .bands
            .iter()
            .map(|value| f32::from_bits(value.load(Ordering::Relaxed)))
            .collect();
        EqSettingsDto {
            enabled: self.enabled.load(Ordering::Relaxed),
            bands,
        }
    }

    fn generation(&self) -> u32 {
        self.generation.load(Ordering::Relaxed)
    }

    fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    fn band_gain(&self, index: usize) -> f32 {
        f32::from_bits(self.bands[index].load(Ordering::Relaxed))
    }
}

struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn peaking(frequency: f32, gain_db: f32, q: f32, sample_rate: f32) -> Self {
        if sample_rate <= 0.0 || frequency >= sample_rate * 0.49 || gain_db.abs() < 0.05 {
            return Self::identity();
        }
        let a = 10f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * frequency / sample_rate;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        let b0 = (1.0 + alpha * a) / a0;
        let b1 = (-2.0 * cos_w) / a0;
        let b2 = (1.0 - alpha * a) / a0;
        let a1 = (-2.0 * cos_w) / a0;
        let a2 = (1.0 - alpha / a) / a0;
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    fn process(&mut self, value: f32) -> f32 {
        let output = self.b0 * value + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = value;
        self.y2 = self.y1;
        self.y1 = output;
        output
    }
}

pub struct EqSource<S> {
    inner: S,
    eq: Arc<EqShared>,
    generation: u32,
    bands: Vec<Biquad>,
    channels: usize,
    channel_index: usize,
    sample_rate: u32,
    bypass: bool,
}

impl<S> EqSource<S>
where
    S: Source<Item = f32>,
{
    pub fn new(inner: S, eq: Arc<EqShared>) -> Self {
        let channels = inner.channels().get() as usize;
        let sample_rate = inner.sample_rate().get();
        let mut source = Self {
            inner,
            eq,
            generation: 0,
            bands: Vec::new(),
            channels,
            channel_index: 0,
            sample_rate,
            bypass: true,
        };
        source.refresh();
        source
    }

    fn refresh(&mut self) {
        let generation = self.eq.generation();
        if generation == self.generation {
            return;
        }
        self.generation = generation;
        self.bypass = !self.eq.enabled();
        let mut bands = Vec::with_capacity(5 * self.channels);
        for band in 0..5 {
            let gain = self.eq.band_gain(band);
            for _ in 0..self.channels {
                bands.push(Biquad::peaking(
                    EQ_BANDS[band],
                    gain,
                    1.0,
                    self.sample_rate as f32,
                ));
            }
        }
        self.bands = bands;
        self.channel_index = 0;
    }
}

impl<S> Iterator for EqSource<S>
where
    S: Source<Item = f32>,
{
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let mut sample = self.inner.next()?;
        self.refresh();
        if self.bypass || self.channels == 0 {
            return Some(sample);
        }
        let channel = self.channel_index % self.channels;
        for band in 0..5 {
            let index = band * self.channels + channel;
            if let Some(filter) = self.bands.get_mut(index) {
                sample = filter.process(sample);
            }
        }
        self.channel_index = (self.channel_index + 1) % self.channels;
        Some(sample)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<S> Source for EqSource<S>
where
    S: Source<Item = f32>,
{
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }

    fn channels(&self) -> ChannelCount {
        self.inner.channels()
    }

    fn sample_rate(&self) -> SampleRate {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let result = self.inner.try_seek(pos);
        if result.is_ok() {
            for filter in &mut self.bands {
                filter.reset();
            }
        }
        result
    }
}
