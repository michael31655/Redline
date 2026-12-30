use crate::eq_parametric::{Filter, Parametric, Shape, MAX_FILTERS};

pub const FREQUENCIES: [f64; 10] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];
pub const MAX_CHANNELS: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Curve {
    pub enabled: bool,
    pub bands: [i8; 10],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Playback {
    Graphic(Curve),
    Parametric(Parametric),
}

impl From<Curve> for Playback {
    fn from(curve: Curve) -> Self {
        Self::Graphic(curve)
    }
}

impl Curve {
    pub fn pack(self) -> u64 {
        self.bands
            .into_iter()
            .enumerate()
            .fold(u64::from(self.enabled), |bits, (i, db)| {
                bits | (u64::from((db.clamp(-12, 12) + 12) as u8) << (i * 5 + 1))
            })
    }

    pub fn unpack(bits: u64) -> Self {
        let mut bands = [0; 10];
        for (index, band) in bands.iter_mut().enumerate() {
            let code = ((bits >> (index * 5 + 1)) & 31) as i8;
            if code > 24 || bits >> 51 != 0 {
                return Self::default();
            }
            *band = code - 12;
        }
        Self {
            enabled: bits & 1 != 0,
            bands,
        }
    }
}

#[derive(Clone, Copy)]
struct Coefficients {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl Coefficients {
    const IDENTITY: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    fn from_filter(filter: Filter, rate: f64) -> Self {
        let omega = std::f64::consts::TAU * f64::from(filter.hz) / rate;
        let (sine, cosine) = omega.sin_cos();
        let alpha = sine / (2.0 * f64::from(filter.q));
        let amplitude = 10.0_f64.powf(f64::from(filter.db) / 40.0);
        let plus = amplitude + 1.0;
        let minus = amplitude - 1.0;
        let slope = 2.0 * alpha * amplitude.sqrt();
        let [b0, b1, b2, a0, a1, a2] = match filter.shape {
            Shape::Peak => [
                1.0 + alpha * amplitude,
                -2.0 * cosine,
                1.0 - alpha * amplitude,
                1.0 + alpha / amplitude,
                -2.0 * cosine,
                1.0 - alpha / amplitude,
            ],
            Shape::LowShelf => [
                amplitude * (plus - minus * cosine + slope),
                2.0 * amplitude * (minus - plus * cosine),
                amplitude * (plus - minus * cosine - slope),
                plus + minus * cosine + slope,
                -2.0 * (minus + plus * cosine),
                plus + minus * cosine - slope,
            ],
            Shape::HighShelf => [
                amplitude * (plus + minus * cosine + slope),
                -2.0 * amplitude * (minus + plus * cosine),
                amplitude * (plus + minus * cosine - slope),
                plus - minus * cosine + slope,
                2.0 * (minus - plus * cosine),
                plus - minus * cosine - slope,
            ],
        };
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    fn magnitude_db(self, omega: f64) -> f64 {
        let (sin, cos) = omega.sin_cos();
        let (sin2, cos2) = (2.0 * omega).sin_cos();
        let num = (self.b0 + self.b1 * cos + self.b2 * cos2).hypot(self.b1 * sin + self.b2 * sin2);
        let den = (1.0 + self.a1 * cos + self.a2 * cos2).hypot(self.a1 * sin + self.a2 * sin2);
        20.0 * (num / den).log10()
    }
}

#[derive(Clone, Copy, Default)]
struct History {
    x: f64,
    y: f64,
}

struct Bank {
    filter: [Coefficients; MAX_FILTERS],
    count: usize,
    history: [[History; MAX_FILTERS]; MAX_CHANNELS],
    preamp: f64,
}

impl Bank {
    fn new(rate: f64, profile: Playback) -> Self {
        let mut bank = Self {
            filter: [Coefficients::IDENTITY; MAX_FILTERS],
            count: 0,
            history: [[History::default(); MAX_FILTERS]; MAX_CHANNELS],
            preamp: 1.0,
        };
        let preamp = match profile {
            Playback::Graphic(curve) if curve.enabled => {
                for (hz, db) in FREQUENCIES.into_iter().zip(curve.bands) {
                    bank.push(
                        rate,
                        Filter {
                            hz: hz as f32,
                            db: f32::from(db),
                            q: std::f32::consts::SQRT_2,
                            shape: Shape::Peak,
                        },
                    );
                }
                -f64::from(curve.bands.into_iter().max().unwrap_or(0).max(0))
            }
            Playback::Parametric(curve) if curve.enabled => {
                for filter in curve.filters.into_iter().flatten() {
                    bank.push(rate, filter);
                }
                f64::from(curve.preamp)
            }
            _ => 0.0,
        };
        bank.preamp = 10.0_f64.powf(preamp / 20.0);
        bank
    }

    fn push(&mut self, rate: f64, filter: Filter) {
        if filter.db != 0.0 && f64::from(filter.hz) < rate * 0.475 {
            self.filter[self.count] = Coefficients::from_filter(filter, rate);
            self.count += 1;
        }
    }

    fn active(&self) -> bool {
        self.count != 0 || self.preamp != 1.0
    }

    fn sample(&mut self, channel: usize, sample: f32) -> f32 {
        let mut next = f64::from(sample) * self.preamp;
        for (coefficients, history) in self.filter[..self.count]
            .iter()
            .zip(&mut self.history[channel])
        {
            let output = coefficients.b0 * next + history.x;
            let x = coefficients.b1 * next - coefficients.a1 * output + history.y;
            let y = coefficients.b2 * next - coefficients.a2 * output;
            history.x = if x.abs() < 1e-28 { 0.0 } else { x };
            history.y = if y.abs() < 1e-28 { 0.0 } else { y };
            next = output;
        }
        next as f32
    }
}

pub fn response<const N: usize>(profile: Playback, rate: f64, hz: [f64; N]) -> [f64; N] {
    let bank = Bank::new(rate, profile);
    let preamp_db = 20.0 * bank.preamp.log10();
    hz.map(|frequency| {
        let omega = std::f64::consts::TAU * frequency / rate;
        preamp_db
            + bank.filter[..bank.count]
                .iter()
                .map(|filter| filter.magnitude_db(omega))
                .sum::<f64>()
    })
}

fn bounded_output(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let excess = value.abs() - 0.98;
    if excess <= 0.0 { value } else { (1.0 - 0.0004 / (0.02 + excess)).copysign(value) }
}

pub struct Processor {
    current: Bank,
    previous: Option<Bank>,
    rate: f64,
    channels: usize,
    profile: Playback,
    pending: Option<Playback>,
    fade_remaining: usize,
    fade_frames: usize,
}

impl Processor {
    pub fn new(rate: f64, channels: usize, profile: impl Into<Playback>) -> Option<Self> {
        if !(8_000.0..=384_000.0).contains(&rate) || !(1..=MAX_CHANNELS).contains(&channels) {
            return None;
        }
        let profile = profile.into();
        Some(Self {
            current: Bank::new(rate, profile),
            previous: None,
            rate,
            channels,
            profile,
            pending: None,
            fade_remaining: 0,
            fade_frames: (rate / 100.0) as usize,
        })
    }

    pub fn set_curve(&mut self, profile: impl Into<Playback>) {
        let profile = profile.into();
        if self.fade_remaining != 0 {
            self.pending = (profile != self.profile).then_some(profile);
            return;
        }
        if self.profile == profile {
            return;
        }
        self.previous = Some(std::mem::replace(
            &mut self.current,
            Bank::new(self.rate, profile),
        ));
        self.fade_remaining = self.fade_frames;
        self.profile = profile;
    }

    pub fn reset(&mut self) {
        if let Some(latest) = self.pending.take() {
            self.current = Bank::new(self.rate, latest);
            self.profile = latest;
        }
        self.current.history = [[History::default(); MAX_FILTERS]; MAX_CHANNELS];
        self.previous = None;
        self.fade_remaining = 0;
    }

    pub fn is_bypassed(&self) -> bool {
        !self.current.active() && self.previous.is_none()
    }

    pub fn process(&mut self, interleaved: &mut [f32]) {
        if self.is_bypassed() {
            return;
        }
        for frame in interleaved.chunks_exact_mut(self.channels) {
            if let Some(previous) = &mut self.previous {
                let mix = 1.0 - self.fade_remaining as f32 / self.fade_frames as f32;
                for (channel, sample) in frame.iter_mut().enumerate() {
                    let dry = if sample.is_finite() { *sample } else { 0.0 };
                    let before = previous.sample(channel, dry);
                    *sample = bounded_output(before + (self.current.sample(channel, dry) - before) * mix);
                }
                self.fade_remaining -= 1;
                if self.fade_remaining == 0 {
                    self.previous = None;
                    if let Some(next) = self.pending.take() {
                        self.set_curve(next);
                    }
                }
            } else if self.current.active() {
                for (channel, sample) in frame.iter_mut().enumerate() {
                    let dry = if sample.is_finite() { *sample } else { 0.0 };
                    *sample = bounded_output(self.current.sample(channel, dry));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bass_filter_changes_the_expected_band_with_stereo_isolation() {
        fn amplitude(hz: f64) -> f64 {
            let mut bands = [0; 10];
            bands[1] = 9;
            let mut eq = Processor::new(
                48_000.0,
                2,
                Curve {
                    enabled: true,
                    bands,
                },
            )
            .unwrap();
            let mut signal = Vec::new();
            for i in 0..48_000 {
                signal.extend([
                    (std::f64::consts::TAU * hz * i as f64 / 48_000.0).sin() as f32 * 0.25,
                    0.0,
                ]);
            }
            eq.process(&mut signal);
            assert!(signal
                .iter()
                .skip(1)
                .step_by(2)
                .all(|sample| *sample == 0.0));
            let squares: f64 = signal[48_000..]
                .iter()
                .step_by(2)
                .map(|&x| f64::from(x).powi(2))
                .sum();
            (squares / 24_000.0).sqrt()
        }
        let ratio = 20.0 * (amplitude(64.0) / amplitude(1000.0)).log10();
        assert!((8.9..9.1).contains(&ratio), "{ratio}");
    }

    #[test]
    fn switching_eq_in_short_buffers_returns_to_clean_stereo_bypass() {
        let eq = Curve { enabled: true, bands: [6; 10] };
        for rate in [44_100, 48_000, 96_000] {
            let mut dsp = Processor::new(rate as f64, 2, Curve::default()).unwrap();
            dsp.set_curve(eq);
            for i in 0..rate / 1000 {
                if i > 0 { dsp.set_curve(Curve::default()); }
                let mut frames = [0.0; 128];
                for frame in frames.as_chunks_mut::<2>().0 { frame[0] = 0.25; }
                dsp.process(&mut frames);
                assert!(frames.as_chunks::<2>().0.iter().all(|frame| frame[0].is_finite() && frame[1] == 0.0));
            }
            assert!(dsp.is_bypassed());
            let mut stereo = [0.1, -0.2, -0.3, 0.4];
            let original = stereo;
            dsp.process(&mut stereo);
            assert_eq!(stereo, original);
        }
    }

    #[test]
    fn extreme_playback_and_rapid_edits_keep_last_request_and_channel_isolation() {
        let bypass = Curve::default();
        for rate in [8_000, 44_100, 48_000, 96_000, 192_000, 384_000] {
            let mut dsp = Processor::new(rate as f64, 2, bypass).unwrap();
            for i in 0..128 {
                let mut profile = Parametric { enabled: true, preamp: 24.0, ..Default::default() };
                profile.filters.fill(Some(Filter { hz: 1000.0, db: 24.0, q: 0.05, shape: Shape::Peak }));
                if i % 2 == 0 { dsp.set_curve(Playback::Parametric(profile)); }
                else { dsp.set_curve(Curve { enabled: true, bands: [-12; 10] }); }
                let mut input = [0.0; 128];
                for (n, frame) in input.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                    frame[0] = [1.0, -1.0, f32::NAN, f32::INFINITY, 0.5][n % 5];
                }
                dsp.process(&mut input);
                assert!(input.as_chunks::<2>().0.iter().all(|f| f[0].abs() <= 1.0 && f[1] == 0.0));
            }
            dsp.set_curve(bypass);
            dsp.process(&mut vec![0.0; rate / 20]);
            assert!(dsp.is_bypassed());
            let mut dry = [1.2, -0.99, 0.75, -0.123];
            let original = dry;
            dsp.process(&mut dry);
            assert_eq!(dry, original);
        }
    }

    #[test]
    fn low_level_sine_stays_linear_and_overload_is_monotonic() {
        let profile = Parametric { enabled: true, preamp: 6.0, ..Default::default() };
        let mut dsp = Processor::new(48_000.0, 1, Playback::Parametric(profile)).unwrap();
        let mut wave = std::array::from_fn::<_, 4800, _>(|i| (i as f32 * std::f32::consts::TAU / 48.).sin() * 0.1);
        let input = wave;
        dsp.process(&mut wave);
        let error = wave.iter().zip(input).map(|(out, dry)| (out - dry * 10f32.powf(0.3)).abs()).fold(0f32, f32::max);
        assert!(error < 1e-6);
        let mut last = 0.0;
        for i in 0..=2000 {
            let x = i as f32 / 1000.0;
            let y = bounded_output(x);
            if x <= 0.98 { assert_eq!(x, y); }
            assert!(y >= last && y <= 1.0);
            assert_eq!(bounded_output(-x), -y);
            last = y;
        }
    }

    #[test]
    fn bypass_and_shared_curve_round_trip() {
        let curve = Curve {
            enabled: true,
            bands: [-12, -7, -4, -1, 0, 1, 4, 7, 9, 12],
        };
        assert_eq!(Curve::unpack(curve.pack()), curve);
        assert_eq!(Curve::unpack(u64::MAX), Curve::default());
        let mut eq = Processor::new(48_000.0, 2, Curve::default()).unwrap();
        let mut samples = [-0.5, 0.125, 0.25, -0.75];
        let original = samples;
        eq.process(&mut samples);
        assert_eq!(samples, original);
        eq.set_curve(curve);
        let mut signal = vec![0.1; 1024];
        eq.process(&mut signal);
        assert_eq!(signal[0], 0.1);
        assert!(signal.iter().all(|sample| sample.is_finite()));
        eq.reset();
    }
}
pub struct MicGain {
    current: f32,
    target: f32,
    step: f32,
    remaining: usize,
    ramp_frames: usize,
}

impl MicGain {
    fn multiplier(setting: u64) -> f32 {
        let values = [
            1.0,
            1.412_537_6,
            1.995_262_3,
            2.818_383,
            3.981_071_7,
            5.623_413,
            7.943_282,
        ];
        usize::try_from(setting)
            .ok()
            .and_then(|index| values.get(index))
            .copied()
            .unwrap_or(1.0)
    }

    pub fn new(rate: f32, setting: u64) -> Self {
        let gain = Self::multiplier(setting);
        Self {
            current: gain,
            target: gain,
            step: 0.0,
            remaining: 0,
            ramp_frames: (rate / 100.0) as usize,
        }
    }

    pub fn reset(&mut self) {
        self.current = self.target;
        self.remaining = 0;
    }

    pub fn process(&mut self, samples: &mut [f32], channels: usize, setting: Option<u64>) {
        if let Some(setting) = setting {
            let target = Self::multiplier(setting);
            if target != self.target {
                self.target = target;
                self.remaining = self.ramp_frames;
                self.step = (target - self.current) / self.remaining as f32;
            }
        }
        if self.remaining == 0 && self.current == 1.0 {
            return;
        }
        for frame in samples.chunks_exact_mut(channels) {
            if self.remaining > 0 {
                self.current += self.step;
                self.remaining -= 1;
                if self.remaining == 0 {
                    self.current = self.target;
                }
            }
            for sample in frame {
                *sample = if sample.is_finite() {
                    (*sample * self.current).clamp(-1.0, 1.0)
                } else {
                    0.0
                };
            }
        }
    }
}

#[cfg(test)]
#[test]
fn microphone_gain_preserves_silence_and_limits_peaks() {
    let mut gain = MicGain::new(48_000.0, 2);
    let mut data = [0.0, 0.25, 0.8, -0.8];
    gain.process(&mut data, 1, None);
    assert_eq!(data[0], 0.0);
    assert!((data[1] - 0.499).abs() < 0.002);
    assert_eq!(data[2..], [1.0, -1.0]);
    let mut malformed = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.25];
    gain.process(&mut malformed, 2, None);
    assert_eq!(malformed[..3], [0.0; 3]);
    assert_eq!(malformed[3], data[1]);
    let mut quiet = [0.0; 960];
    gain.process(&mut quiet, 1, Some(0));
    assert!(quiet.iter().all(|sample| *sample == 0.0));
    let mut bypass = [0.3];
    gain.reset();
    gain.process(&mut bypass, 1, None);
    assert_eq!(bypass, [0.3]);
}
