use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};
pub mod dynamics;
mod spatial;
mod studio;
pub use spatial::Spatial;
pub use studio::{Studio, Surround};

pub type Frame = [f32; 2];
const BANDS: usize = 20;
const STAGES: usize = 2 * BANDS + 1;
const TAPS: usize = 257;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Bell,
    Low,
    High,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Band {
    pub hz: f64,
    pub gain: f64,
    pub q: f64,
    pub shape: Shape,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Pass {
    Off,
    Low,
    High,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Method {
    Iir,
    Fir,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub volume: f64,
    pub muted: bool,
    pub bypass: bool,
    pub eq: bool,
    pub bands: Vec<Band>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub studio: Option<Studio>,
    pub preamp: f64,
    pub balance: f64,
    pub width: f64,
    #[serde(default)]
    pub spatial: Spatial,
    pub pass: Pass,
    pub method: Method,
    pub cutoff: f64,
}

#[derive(Clone, Copy, PartialEq)]
struct Coeff {
    b: [f64; 3],
    a: [f64; 2],
}

impl Coeff {
    const ID: Self = Self {
        b: [1., 0., 0.],
        a: [0., 0.],
    };
    fn normalized(b: [f64; 3], a: [f64; 3]) -> Self {
        Self {
            b: b.map(|x| x / a[0]),
            a: [a[1] / a[0], a[2] / a[0]],
        }
    }
    // RBJ biquad coefficients. Q applies to both shelf and bell responses.
    fn band(b: Band, rate: f64) -> Self {
        if !b.enabled || b.gain == 0. || b.hz >= rate * 0.5 {
            return Self::ID;
        }
        let a = 10_f64.powf(b.gain / 40.);
        let (s, c) = (TAU * b.hz / rate).sin_cos();
        let alpha = s / (2. * b.q);
        let r = 2. * a.sqrt() * alpha;
        let (p, m) = (a + 1., a - 1.);
        match b.shape {
            Shape::Bell => Self::normalized(
                [1. + alpha * a, -2. * c, 1. - alpha * a],
                [1. + alpha / a, -2. * c, 1. - alpha / a],
            ),
            Shape::Low => Self::normalized(
                [
                    a * (p - m * c + r),
                    2. * a * (m - p * c),
                    a * (p - m * c - r),
                ],
                [p + m * c + r, -2. * (m + p * c), p + m * c - r],
            ),
            Shape::High => Self::normalized(
                [
                    a * (p + m * c + r),
                    -2. * a * (m + p * c),
                    a * (p + m * c - r),
                ],
                [p - m * c + r, 2. * (m - p * c), p - m * c - r],
            ),
        }
    }
    fn pass(kind: Pass, f: f64) -> Self {
        let (s, c) = (TAU * f).sin_cos();
        let alpha = s / std::f64::consts::SQRT_2;
        let sign = if kind == Pass::Low { 1. } else { -1. };
        let n = (1. - sign * c) / 2.;
        Self::normalized([n, 2. * sign * n, n], [1. + alpha, -2. * c, 1. - alpha])
    }
}

pub fn fir(kind: Pass, cutoff: f64) -> [f32; TAPS] {
    let mut h = [0.; TAPS];
    let mid = TAPS / 2;
    let mut sum = 0.;
    for (i, x) in h.iter_mut().enumerate() {
        let t = i as f64 - mid as f64;
        let u = TAU * i as f64 / (TAPS - 1) as f64;
        let w = 0.42 - 0.5 * u.cos() + 0.08 * (2. * u).cos();
        *x = if i == mid {
            2. * cutoff
        } else {
            w * (TAU * cutoff * t).sin() / (PI * t)
        };
        sum += *x;
    }
    for x in &mut h {
        *x /= sum;
    }
    if kind == Pass::High {
        for x in &mut h {
            *x = -*x;
        }
        h[mid] += 1.;
    }
    h.map(|x| x as f32)
}

#[derive(Clone, Copy)]
pub struct Plan {
    coeff: [Coeff; STAGES],
    kernel: Option<[f32; TAPS]>,
    used: usize,
    studio: studio::Design,
    level: Frame,
    width: f32,
    spatial: Option<spatial::Mix>,
}

impl Settings {
    pub fn prepare(&self, rate: u32) -> Result<Plan> {
        ensure!((8000..=768000).contains(&rate), "Unsupported stream rate");
        let rate = rate as f64;
        ensure!(
            (0.0..=1.).contains(&self.volume)
                && (-30.0..=12.).contains(&self.preamp)
                && (-1.0..=1.).contains(&self.balance)
                && (0.0..=2.).contains(&self.width)
                && (0.0..=1.).contains(&self.spatial.separation)
                && (0.0..=1.).contains(&self.spatial.depth),
            "Invalid gain or stereo matrix"
        );
        let mut p = Plan {
            coeff: [Coeff::ID; STAGES],
            kernel: None,
            used: 0,
            studio: studio::Design::empty(rate),
            level: [0.; 2],
            width: 1.,
            spatial: None,
        };
        ensure!(
            matches!(self.bands.len(), 10 | 20),
            "Expected 10 or 20 EQ bands"
        );
        let studio = self.studio.clone().unwrap_or_default();
        studio.validate()?;
        let mut amp = if self.muted {
            0.
        } else {
            self.volume * self.volume
        };
        if self.bypass {
            p.level = [amp as f32; 2];
            return Ok(p);
        }
        p.studio = studio.prepare(rate);
        amp *= 10_f64.powf((self.preamp + studio.trim()) / 20.);
        p.level = [
            (amp * (1. - self.balance.max(0.))) as f32,
            (amp * (1. + self.balance.min(0.))) as f32,
        ];
        p.width = self.width as f32;
        p.spatial = self.spatial.mix();
        {
            for (index, &b) in self
                .bands
                .iter()
                .filter(|_| self.eq)
                .chain(studio.correction())
                .enumerate()
            {
                ensure!(
                    (20.0..=20000.).contains(&b.hz)
                        && (-12.0..=12.).contains(&b.gain)
                        && (0.2..=10.).contains(&b.q),
                    "Invalid band {}",
                    index + 1
                );
                let co = Coeff::band(b, rate);
                if co != Coeff::ID {
                    p.coeff[p.used] = co;
                    p.used += 1;
                }
            }
        }
        if self.pass != Pass::Off {
            ensure!(
                (20.0..=20000.).contains(&self.cutoff) && self.cutoff < rate / 2.,
                "Filter cutoff must be below Nyquist"
            );
            let f = self.cutoff / rate;
            match self.method {
                Method::Iir => {
                    p.coeff[p.used] = Coeff::pass(self.pass, f);
                    p.used += 1;
                }
                Method::Fir => p.kernel = Some(fir(self.pass, f)),
            }
        }
        Ok(p)
    }
}

#[derive(Clone)]
struct Chain {
    plan: Plan,
    studio: studio::State,
    dynamics: dynamics::Dynamics,
    state: [[[f64; 2]; 2]; STAGES],
    history: [Frame; TAPS],
    head: usize,
}

impl Chain {
    fn new(plan: Plan) -> Self {
        Self {
            plan,
            studio: studio::State::default(),
            dynamics: dynamics::Dynamics::new(plan.studio.rate),
            state: [[[0.; 2]; 2]; STAGES],
            history: [[0.; 2]; TAPS],
            head: 0,
        }
    }
    fn process(&mut self, input: Frame, cues: [f64; 6]) -> Frame {
        let input = self
            .plan
            .spatial
            .map_or(input, |mix| mix.apply(input, cues));
        let input = self.studio.process(&self.plan.studio, input);
        let mid = (input[0] + input[1]) * 0.5;
        let side = (input[0] - input[1]) * 0.5 * self.plan.width;
        let mut frame = [(mid + side) as f64, (mid - side) as f64];
        for (co, states) in self.plan.coeff[..self.plan.used]
            .iter()
            .zip(self.state.iter_mut())
        {
            for (x, z) in frame.iter_mut().zip(states) {
                let y = co.b[0] * *x + z[0];
                z[0] = co.b[1] * *x - co.a[0] * y + z[1];
                z[1] = co.b[2] * *x - co.a[1] * y;
                *x = y;
            }
        }
        let mut out = frame.map(|x| x as f32);
        if let Some(h) = &self.plan.kernel {
            self.history[self.head] = out;
            let mut acc = [0.; 2];
            // Mirror-symmetric impulse response halves the multiply count.
            let mid = TAPS / 2;
            for (i, &coef) in h[..mid].iter().enumerate() {
                let a = self.history[(self.head + TAPS - i) % TAPS];
                let b = self.history[(self.head + 1 + i) % TAPS];
                acc[0] += coef * (a[0] + b[0]);
                acc[1] += coef * (a[1] + b[1]);
            }
            let center = self.history[(self.head + TAPS - mid) % TAPS];
            out = [acc[0] + h[mid] * center[0], acc[1] + h[mid] * center[1]];
            self.head = (self.head + 1) % TAPS;
        }
        let output = [out[0] * self.plan.level[0], out[1] * self.plan.level[1]];
        self.dynamics.process(output, self.plan.studio.params)
    }
}

pub struct Processor {
    spatial: spatial::Stage,
    current: Chain,
    previous: Chain,
    fade: usize,
    ramp: usize,
}
impl Processor {
    pub fn new(plan: Plan, rate: u32) -> Self {
        let current = Chain::new(plan);
        Self {
            spatial: spatial::Stage::new(rate),
            previous: current.clone(),
            current,
            fade: 0,
            ramp: rate as usize / 200,
        }
    }
    pub fn update(&mut self, plan: Plan) {
        self.previous.clone_from(&self.current);
        // State in the transposed form depends on the coefficients. A reset
        // on changed stages prevents stale resonances after a large edit.
        for (i, (&before, &after)) in self.current.plan.coeff.iter().zip(&plan.coeff).enumerate() {
            if before != after {
                self.current.state[i] = [[0.; 2]; 2];
            }
        }
        if self.current.plan.kernel.is_none() && plan.kernel.is_some() {
            self.current.history.fill([0.; 2]);
        }
        if self.current.plan.studio.reset_for(&plan.studio) {
            self.current.studio = studio::State::default();
        }
        if self.current.plan.studio.params != plan.studio.params && !plan.studio.params.active() {
            self.current.dynamics = dynamics::Dynamics::new(plan.studio.rate);
        }
        self.current.plan = plan;
        self.fade = self.ramp;
    }
    pub fn process(&mut self, x: Frame) -> Frame {
        let needed = self.current.plan.spatial.is_some()
            || (self.fade > 0 && self.previous.plan.spatial.is_some());
        let cues = self.spatial.cues(x, needed);
        let mut y = self.current.process(x, cues);
        if self.fade > 0 {
            let z = self.previous.process(x, cues);
            let t = self.fade as f32 / self.ramp as f32;
            for c in 0..2 {
                y[c] += t * (z[c] - y[c]);
            }
            self.fade -= 1;
        }
        y.map(|s| if s.is_finite() { s.clamp(-1., 1.) } else { 0. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn defaults() -> Settings {
        Settings {
            volume: 1.,
            muted: false,
            bypass: false,
            eq: true,
            studio: None,
            bands: vec![
                Band {
                    hz: 1000.,
                    gain: 0.,
                    q: 1.,
                    shape: Shape::Bell,
                    enabled: true,
                };
                10
            ],
            preamp: 0.,
            balance: 0.,
            width: 1.,
            spatial: Spatial::default(),
            pass: Pass::Off,
            method: Method::Iir,
            cutoff: 2000.,
        }
    }
    fn measure(s: &Settings, hz: f64) -> f64 {
        let mut p = Processor::new(s.prepare(48000).unwrap(), 48000);
        let mut energy = 0.;
        for n in 0..9600 {
            let x = (TAU * hz * n as f64 / 48000.).sin() as f32 * 0.1;
            let y = p.process([x, x])[0];
            if n >= 4800 {
                energy += y as f64 * y as f64
            }
        }
        10. * (energy / 24.).log10()
    }
    #[test]
    fn bell_and_bypass() {
        let mut s = defaults();
        s.bands[0].gain = 6.;
        assert!((measure(&s, 1000.) - 6.).abs() < 0.01);
        s.bypass = true;
        assert!(measure(&s, 1000.).abs() < 0.01);
        s.muted = true;
        assert!(measure(&s, 1000.).is_infinite());
    }
    #[test]
    fn filters_attenuate_stopband() {
        let mut s = defaults();
        for method in [Method::Iir, Method::Fir] {
            s.method = method;
            s.pass = Pass::Low;
            assert!(measure(&s, 12000.) < -28.);
            assert!(measure(&s, 200.).abs() < 0.1);
            s.pass = Pass::High;
            assert!(measure(&s, 200.) < -28.);
            assert!(measure(&s, 12000.).abs() < 0.1);
        }
    }
    #[test]
    fn spatial_direct_arrival_mono_sum_and_bypass() {
        for rate in [44100, 48000, 384000, 768000] {
            let mut s = defaults();
            s.spatial.enabled = true;
            let mut p = Processor::new(s.prepare(rate).unwrap(), rate);
            let first = p.process([0.2, 0.]);
            assert!(first[0] > 0.13 && first[1] < -0.01);
            let mut late = 0_f32;
            for i in 0..rate / 40 {
                let y = p.process([0.; 2]);
                assert!((y[0] + y[1]).abs() < 1e-7);
                if i > rate / 250 {
                    late = late.max(y[0].abs());
                }
            }
            assert!(late > 0.00001);
            s.bypass = true;
            p.update(s.prepare(rate).unwrap());
            for _ in 0..rate / 100 {
                p.process([0.2, -0.1]);
            }
            assert_eq!(p.process([0.25, -0.125]), [0.25, -0.125]);
            s.spatial.depth = 1.01;
            assert!(s.prepare(rate).is_err());
        }
    }
    #[test]
    fn separation_leaves_centered_beats_in_the_middle() {
        let mut s = defaults();
        s.spatial.enabled = true;
        s.spatial.depth = 0.;
        let mut p = Processor::new(s.prepare(48000).unwrap(), 48000);
        for i in 0..4800 {
            let x = (i as f32 * 0.03).sin() * 0.2;
            let y = p.process([x, x]);
            assert_eq!(y[0], y[1]);
        }
    }
    #[test]
    fn extended_eq_and_headphone_profile_are_independent() {
        let mut s = defaults();
        s.bands.extend(s.bands.clone());
        s.bands[19].gain = 3.;
        assert!((measure(&s, 1000.) - 3.).abs() < 0.01);
        s.studio=Some(serde_json::from_value(serde_json::json!({
            "phones":{"name":"IEM","enabled":true,"preamp":-1.,"bands":[{"shape":"bell","hz":1000.,"gain":-4.,"q":1.5,"enabled":true}]}
        })).unwrap());
        assert!((measure(&s, 1000.) + 2.).abs() < 0.01);
        s.eq = false;
        assert!((measure(&s, 1000.) + 5.).abs() < 0.01);
        s.bands.pop();
        assert!(s.prepare(48000).is_err());
    }
    #[test]
    fn centered_sub_and_binaural_arrival() {
        let mut s = defaults();
        s.studio = Some(Studio {
            anchor: 1.,
            ..Default::default()
        });
        assert!(measure(&s, 40.).abs() < 0.01);
        let mut p = Processor::new(s.prepare(48000).unwrap(), 48000);
        let mut peak = 0_f32;
        for n in 0..9600 {
            let x = (TAU * 40. * n as f64 / 48000.).sin() as f32;
            let y = p.process([x, -x]);
            if n > 4800 {
                peak = peak.max(y[0].abs());
            }
        }
        assert!(peak < 0.15);
        s.studio = Some(Studio {
            binaural: 1.,
            ..Default::default()
        });
        for rate in [8000, 44100, 48000, 384000, 768000] {
            let mut p = Processor::new(s.prepare(rate).unwrap(), rate);
            let first = p.process([1., 0.]);
            assert!(first[0] > 0.6 && first[1] == 0.);
            let n = (1..=256).find(|_| p.process([0., 0.])[1] > 0.).unwrap();
            assert_eq!(n, (rate as f64 * 0.000326246579).round() as usize);
        }
    }
    #[test]
    fn surround_routes_rear_and_center() {
        use symphonia::core::audio::Channels as C;
        let base = C::FRONT_LEFT
            | C::FRONT_RIGHT
            | C::FRONT_CENTRE
            | C::LFE1
            | C::REAR_LEFT
            | C::REAR_RIGHT;
        for layout in [base, base | C::SIDE_LEFT | C::SIDE_RIGHT] {
            let mut render = Surround::new(layout, 48000).unwrap();
            let mut samples = vec![0.; layout.count()];
            samples[2] = 1.;
            let center = render.process(&samples);
            assert!(center[0] > 0. && center[0] == center[1]);
            samples[2] = 0.;
            samples[5] = 1.;
            let rear = render.process(&samples);
            assert!(rear[1] > 0. && rear[0] == 0.);
            samples.fill(0.);
            assert!((0..48).any(|_| render.process(&samples)[0] > 0.));
        }
    }
    #[test]
    fn invalid_ranges_rejected() {
        let mut s = defaults();
        s.bands[0].q = 0.;
        assert!(s.prepare(48000).is_err());
        s.bands[0].q = 1.;
        s.pass = Pass::Low;
        s.cutoff = 20000.;
        assert!(s.prepare(32000).is_err());
    }
}
