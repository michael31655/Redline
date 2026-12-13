pub const FREQUENCIES: [f64; 10] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];
pub const MAX_CHANNELS: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Curve {
    pub enabled: bool,
    pub bands: [i8; 10],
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

    fn peak(hz: f64, rate: f64, gain: i8) -> Self {
        if gain == 0 || hz >= rate * 0.475 {
            return Self::IDENTITY;
        }
        // RBJ peaking biquad, with adjacent bands one octave apart.
        let omega = std::f64::consts::TAU * hz / rate;
        let (sine, cosine) = omega.sin_cos();
        let alpha = sine / (2.0 * std::f64::consts::SQRT_2);
        let amplitude = 10.0_f64.powf(f64::from(gain) / 40.0);
        let denominator = 1.0 + alpha / amplitude;
        Self {
            b0: (1.0 + alpha * amplitude) / denominator,
            b1: -2.0 * cosine / denominator,
            b2: (1.0 - alpha * amplitude) / denominator,
            a1: -2.0 * cosine / denominator,
            a2: (1.0 - alpha / amplitude) / denominator,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct History {
    x: f64,
    y: f64,
}

struct Bank {
    filter: [Coefficients; 10],
    history: [[History; 10]; MAX_CHANNELS],
    preamp: f64,
    active: bool,
}

impl Bank {
    fn new(rate: f64, curve: Curve) -> Self {
        let active = curve.enabled && curve.bands.iter().any(|&gain| gain != 0);
        let mut filter = [Coefficients::IDENTITY; 10];
        let max_boost = curve.bands.into_iter().max().unwrap_or(0).max(0);
        if active {
            for (index, slot) in filter.iter_mut().enumerate() {
                *slot = Coefficients::peak(FREQUENCIES[index], rate, curve.bands[index]);
            }
        }
        Self {
            filter,
            history: [[History::default(); 10]; MAX_CHANNELS],
            preamp: if active {
                10.0_f64.powf(-f64::from(max_boost) / 20.0)
            } else {
                1.0
            },
            active,
        }
    }

    fn sample(&mut self, channel: usize, sample: f32) -> f32 {
        if !self.active {
            return sample;
        }
        let mut next = f64::from(sample) * self.preamp;
        for (coefficients, history) in self.filter.iter().zip(&mut self.history[channel]) {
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

pub struct Processor {
    current: Bank,
    previous: Option<Bank>,
    rate: f64,
    channels: usize,
    profile: Curve,
    fade_remaining: usize,
    fade_frames: usize,
}

impl Processor {
    pub fn new(rate: f64, channels: usize, profile: Curve) -> Option<Self> {
        if !(8_000.0..=384_000.0).contains(&rate) || !(1..=MAX_CHANNELS).contains(&channels) {
            return None;
        }
        Some(Self {
            current: Bank::new(rate, profile),
            previous: None,
            rate,
            channels,
            profile,
            fade_remaining: 0,
            fade_frames: (rate / 100.0) as usize,
        })
    }

    pub fn set_curve(&mut self, profile: Curve) {
        if self.profile == profile || self.fade_remaining != 0 {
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
        self.current.history = [[History::default(); 10]; MAX_CHANNELS];
        self.previous = None;
        self.fade_remaining = 0;
    }

    pub fn is_bypassed(&self) -> bool {
        !self.current.active && self.previous.is_none()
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
                    *sample = before + (self.current.sample(channel, dry) - before) * mix;
                }
                self.fade_remaining -= 1;
                if self.fade_remaining == 0 {
                    self.previous = None
                }
            } else if self.current.active {
                for (channel, sample) in frame.iter_mut().enumerate() {
                    let dry = if sample.is_finite() { *sample } else { 0.0 };
                    *sample = self.current.sample(channel, dry);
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
        // An invalid setting bypasses the boost.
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
                *sample = (*sample * self.current).clamp(-1.0, 1.0);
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
    let mut quiet = [0.0; 960];
    gain.process(&mut quiet, 1, Some(0));
    assert!(quiet.iter().all(|sample| *sample == 0.0));
    let mut bypass = [0.3];
    gain.reset();
    gain.process(&mut bypass, 1, None);
    assert_eq!(bypass, [0.3]);
}
