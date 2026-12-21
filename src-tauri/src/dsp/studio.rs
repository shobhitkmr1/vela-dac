//! Mid/side tone shaping and an analytic pair of virtual loudspeakers.
//! Render the same coefficients in the player and the Spark APO profile.
use super::{dynamics::Params, Band, Coeff, Frame, Shape};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Studio {
    pub focus: f64,
    pub detail: f64,
    pub anchor: f64,
    pub binaural: f64,
    pub bass: f32,
    pub loudness: f32,
    pub limit: bool,
    pub system_dynamics: bool,
    pub phones: Option<Correction>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Correction {
    enabled: bool,
    name: String,
    preamp: f64,
    bands: Vec<Band>,
}
fn bell(hz: f64, gain: f64, q: f64, shape: Shape) -> Band {
    Band {
        hz,
        gain,
        q,
        shape,
        enabled: true,
    }
}
impl Studio {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            [
                self.focus,
                self.detail,
                self.anchor,
                self.binaural,
                self.bass as f64,
                self.loudness as f64
            ]
            .iter()
            .all(|v| (0.0..=1.).contains(v)),
            "Studio controls must be between 0 and 100%"
        );
        if let Some(c) = &self.phones {
            ensure!(
                (1..=20).contains(&c.bands.len())
                    && (-30.0..=0.).contains(&c.preamp)
                    && c.name.len() <= 256
                    && !c.name.contains(char::is_control),
                "Invalid headphone profile"
            );
            ensure!(
                c.bands.iter().all(|b| (20.0..=20000.).contains(&b.hz)
                    && (-12.0..=12.).contains(&b.gain)
                    && (0.2..=10.).contains(&b.q)),
                "Headphone filters outside supported range"
            );
        }
        Ok(())
    }
    pub fn correction(&self) -> &[Band] {
        self.phones
            .as_ref()
            .filter(|c| c.enabled)
            .map_or(&[], |c| c.bands.as_slice())
    }
    pub fn trim(&self) -> f64 {
        self.phones
            .as_ref()
            .filter(|c| c.enabled)
            .map_or(0., |c| c.preamp)
            - (2.4 * self.focus).max(2.6 * self.detail)
    }
    fn matrix(&self) -> [Band; 4] {
        [
            bell(310., -1.8 * self.focus, 0.9, Shape::Bell),
            bell(2480., 2.4 * self.focus, 0.88, Shape::Bell),
            bell(135., -18. * self.anchor, 0.707, Shape::Low),
            bell(3800., 2.6 * self.detail, 0.65, Shape::Bell),
        ]
    }
    pub fn params(&self) -> Params {
        Params {
            bass: self.bass,
            loudness: self.loudness,
            limit: self.limit,
        }
    }
    pub(super) fn prepare(&self, rate: f64) -> Design {
        let mut d = Design::empty(rate);
        d.params = self.params();
        d.matrix = self.matrix().map(|b| Coeff::band(b, rate));
        d.mix = 0.48 * self.binaural;
        d
    }
    pub fn apo(&self, text: &mut String) {
        if self.binaural > 0. {
            let g = 0.48 * self.binaural;
            let a = 1. / (1. + g);
            text.push_str("Copy: VHL=L VHR=R\r\nChannel: VHL VHR\r\n");
            shadow().apo(text);
            write!(text,"Delay: {:.9} ms\r\nCopy: L={a:.9}*L+{:.9}*VHR R={a:.9}*R+{:.9}*VHL\r\nChannel: L R\r\n",itd_ms(38.),g*a,g*a).unwrap();
        }
        if self.focus + self.detail + self.anchor > 0. {
            text.push_str("Copy: VCM=0.5*L+0.5*R VCS=0.5*L+-0.5*R\r\nChannel: VCM\r\n");
            for (i, b) in self.matrix().iter().enumerate() {
                if i == 2 {
                    text.push_str("Channel: VCS\r\n");
                }
                b.apo(text);
            }
            text.push_str("Copy: L=VCM+VCS R=VCM+-1.0*VCS\r\nChannel: L R\r\n");
        }
    }
}
impl Band {
    pub fn apo(&self, text: &mut String) {
        if !self.enabled || self.gain == 0. {
            return;
        }
        let kind = match self.shape {
            Shape::Bell => "PK",
            Shape::Low => "LSC",
            Shape::High => "HSC",
        };
        write!(
            text,
            "If: sampleRate > {}\r\nFilter: ON {kind} Fc {} Hz Gain {} dB Q {}\r\nEndIf:\r\n",
            2. * self.hz,
            self.hz,
            self.gain,
            self.q
        )
        .unwrap();
    }
}
// Woodworth spherical head approximation with an 8.75 cm radius.
fn itd_ms(azimuth: f64) -> f64 {
    let theta = azimuth.min(180. - azimuth).to_radians();
    87.5 * (theta + theta.sin()) / 343.
}
fn shadow() -> Band {
    bell(1550., -10., 0.707, Shape::High)
}
fn tick(c: Coeff, z: &mut [f64; 2], x: f64) -> f64 {
    let y = c.b[0] * x + z[0];
    z[0] = c.b[1] * x - c.a[0] * y + z[1];
    z[1] = c.b[2] * x - c.a[1] * y;
    y
}

#[derive(Clone, Copy)]
pub(super) struct Design {
    pub rate: f32,
    pub matrix: [Coeff; 4],
    shadow: Coeff,
    mix: f64,
    delay: usize,
    pub params: Params,
}
impl Design {
    pub fn reset_for(&self, next: &Self) -> bool {
        self.matrix != next.matrix || (self.mix == 0.) != (next.mix == 0.)
    }
    pub fn empty(rate: f64) -> Self {
        Self {
            rate: rate as f32,
            matrix: [Coeff::ID; 4],
            shadow: Coeff::band(shadow(), rate),
            mix: 0.,
            delay: (itd_ms(38.) * rate / 1000.).round() as usize,
            params: Params::default(),
        }
    }
}
#[derive(Clone)]
pub(super) struct State {
    z: [[f64; 2]; 6],
    delay: [Frame; 256],
    pos: usize,
}
impl Default for State {
    fn default() -> Self {
        Self {
            z: [[0.; 2]; 6],
            delay: [[0.; 2]; 256],
            pos: 0,
        }
    }
}
impl State {
    pub fn process(&mut self, d: &Design, input: Frame) -> Frame {
        let [mut l, mut r] = input.map(f64::from);
        if d.mix > 0. {
            let [a, b] = self.delay[self.pos];
            self.delay[self.pos] = [
                tick(d.shadow, &mut self.z[4], l) as f32,
                tick(d.shadow, &mut self.z[5], r) as f32,
            ];
            self.pos = (self.pos + 1) % d.delay;
            l = (l + d.mix * b as f64) / (1. + d.mix);
            r = (r + d.mix * a as f64) / (1. + d.mix);
        }
        let mut ms = [(l + r) * 0.5, (l - r) * 0.5];
        for (i, c) in d.matrix.iter().enumerate() {
            if *c != Coeff::ID {
                ms[i / 2] = tick(*c, &mut self.z[i], ms[i / 2]);
            }
        }
        [(ms[0] + ms[1]) as f32, (ms[0] - ms[1]) as f32]
    }
}

// Channel order is supplied by Symphonia. LFE and center stay centered.
// Rear channels have a broad pinna notch in addition to the far-ear shelf.
pub struct Surround(Vec<Speaker>);
struct Speaker {
    ear: usize,
    center: bool,
    volume: f64,
    rear: Coeff,
    far: Coeff,
    z: [[f64; 2]; 2],
    delay: Vec<f64>,
    pos: usize,
}
impl Surround {
    pub fn new(layout: symphonia::core::audio::Channels, rate: u32) -> Result<Self> {
        use symphonia::core::audio::Channels as C;
        let mut speakers = Vec::new();
        for ch in layout.iter() {
            let (ear, angle, gain) = match ch {
                C::FRONT_LEFT => (0, 30., 1.),
                C::FRONT_RIGHT => (1, 30., 1.),
                C::FRONT_CENTRE => (0, 0., 0.85),
                C::LFE1 => (0, 0., 0.42),
                C::REAR_LEFT => (0, 135., 0.75),
                C::REAR_RIGHT => (1, 135., 0.75),
                C::SIDE_LEFT => (0, 90., 0.75),
                C::SIDE_RIGHT => (1, 90., 0.75),
                _ => anyhow::bail!("Unsupported speaker location for headphone surround"),
            };
            let n = (itd_ms(angle) * rate as f64 / 1000.).round() as usize;
            speakers.push(Speaker {
                ear,
                center: angle == 0.,
                volume: gain * 0.29,
                rear: if angle > 90. {
                    Coeff::band(bell(6100., -6., 1.2, Shape::Bell), rate as f64)
                } else {
                    Coeff::ID
                },
                far: Coeff::band(
                    bell(
                        1550.,
                        -6. - 8. * angle.to_radians().sin(),
                        0.707,
                        Shape::High,
                    ),
                    rate as f64,
                ),
                z: [[0.; 2]; 2],
                delay: vec![0.; n.max(1)],
                pos: 0,
            });
        }
        Ok(Self(speakers))
    }
    pub fn process(&mut self, samples: &[f32]) -> Frame {
        let mut ears = [0.; 2];
        for (s, &v) in self.0.iter_mut().zip(samples) {
            let dry = tick(s.rear, &mut s.z[0], v as f64 * s.volume);
            ears[s.ear] += dry;
            ears[1 - s.ear] += if s.center {
                dry
            } else {
                let val = s.delay[s.pos];
                s.delay[s.pos] = tick(s.far, &mut s.z[1], dry) * 0.54;
                s.pos = (s.pos + 1) % s.delay.len();
                val
            };
        }
        ears.map(|v| v as f32)
    }
}
