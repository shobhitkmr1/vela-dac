//! Parallel headphone cues. The delayed paths only feed the difference
//! channel. A mono fold-down cancels all of them, including the room taps.
use super::{Coeff, Frame, Pass};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Copy, Clone, Deserialize, Serialize)]
pub struct Spatial {
    pub enabled: bool,
    pub separation: f64,
    pub depth: f64,
}

impl Default for Spatial {
    fn default() -> Self {
        Self {
            enabled: false,
            separation: 0.72,
            depth: 0.22,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Design {
    side_hz: u32,
    shadow_hz: u32,
    center_hz: u32,
    room_hz: u32,
    ms: [f64; 5],
    mix: [f64; 6],
    trim: [f64; 2],
}

static DESIGN: LazyLock<Design> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../src/spatial.json"))
        .expect("embedded spatial design")
});

#[derive(Clone, Copy, Default)]
pub(super) struct Mix {
    gains: [f64; 6],
    trim: f64,
}

impl Spatial {
    pub fn active(self) -> bool {
        self.enabled && (self.separation > 0. || self.depth > 0.)
    }

    pub(super) fn mix(self) -> Option<Mix> {
        if !self.active() {
            return None;
        }
        let mut gains = DESIGN.mix;
        for (i, g) in gains.iter_mut().enumerate() {
            *g *= if i < 2 { self.separation } else { self.depth };
        }
        let trim = 1. / (1. + DESIGN.trim[0] * self.separation + DESIGN.trim[1] * self.depth);
        Some(Mix { gains, trim })
    }

    pub fn apo(self, text: &mut String) {
        let Some(mix) = self.mix() else { return };
        let d = &*DESIGN;
        text.push_str("# Vela headphone spatial\r\nCopy: VS=0.5*L+-0.5*R VM=0.5*L+0.5*R\r\n");
        let filter = |ch: &str, kind: &str, hz: u32| {
            format!("Channel: {ch}\r\nFilter: ON {kind}Q Fc {hz} Hz Q 0.7071067812\r\n")
        };
        text.push_str(&filter("VS", "HP", d.side_hz));
        text.push_str("Copy: VX=VS VA=VS\r\n");
        text.push_str(&filter("VX", "LP", d.shadow_hz));
        text.push_str(&filter("VM", "HP", d.center_hz));
        text.push_str(&filter("VM VA", "LP", d.room_hz));
        text.push_str("Copy: VB=VA VC=VM\r\n");
        for (ch, ms) in ["VX", "VA", "VB", "VM", "VC"].into_iter().zip(d.ms) {
            text.push_str(&format!("Channel: {ch}\r\nDelay: {ms} ms\r\n"));
        }
        let mut sum = String::new();
        for (ch, g) in ["VS", "VX", "VA", "VB", "VM", "VC"]
            .into_iter()
            .zip(mix.gains)
        {
            if !sum.is_empty() {
                sum.push('+')
            }
            sum.push_str(&format!("{g:.9}*{ch}"));
        }
        text.push_str(&format!(
            "Copy: VZ={sum}\r\nCopy: L=L+VZ R=R+-1.0*VZ\r\nChannel: L R\r\nPreamp: {:.8} dB\r\n",
            20. * mix.trim.log10()
        ));
    }
}

struct Filter {
    c: Coeff,
    z: [f64; 2],
}
impl Filter {
    fn step(&mut self, x: f64) -> f64 {
        let y = self.c.b[0] * x + self.z[0];
        self.z[0] = self.c.b[1] * x - self.c.a[0] * y + self.z[1];
        self.z[1] = self.c.b[2] * x - self.c.a[1] * y;
        y
    }
}

pub(super) struct Stage {
    filters: [Filter; 5],
    history: Vec<[f32; 3]>,
    delay: [usize; 5],
    head: usize,
    filled: usize,
}

impl Stage {
    pub fn new(rate: u32) -> Self {
        let d = &*DESIGN;
        let delay = d.ms.map(|ms| (ms * rate as f64 / 1000.).round() as usize);
        let filters = [
            (Pass::High, d.side_hz),
            (Pass::Low, d.shadow_hz),
            (Pass::Low, d.room_hz),
            (Pass::High, d.center_hz),
            (Pass::Low, d.room_hz),
        ]
        .map(|(pass, hz)| Filter {
            c: Coeff::pass(pass, hz as f64 / rate as f64),
            z: [0.; 2],
        });
        Self {
            filters,
            history: vec![[0.; 3]; delay[4] + 1],
            delay,
            head: 0,
            filled: 0,
        }
    }

    // One delay line serves both sides of the edit crossfade. Never allocate
    // or copy the history on a real-time callback.
    pub fn cues(&mut self, input: Frame, needed: bool) -> [f64; 6] {
        if !needed {
            if self.filled > 0 {
                self.filled = 0;
                for f in &mut self.filters {
                    f.z = [0.; 2];
                }
            }
            return [0.; 6];
        }
        let [hp, shadow, room, center, wall] = &mut self.filters;
        let side = hp.step((input[0] - input[1]) as f64 * 0.5);
        let mid = center.step((input[0] + input[1]) as f64 * 0.5);
        self.history[self.head] = [
            shadow.step(side) as f32,
            room.step(side) as f32,
            wall.step(mid) as f32,
        ];
        let len = self.history.len();
        let mut taps = [side, 0., 0., 0., 0., 0.];
        for (i, channel) in [0, 1, 1, 2, 2].into_iter().enumerate() {
            let n = self.delay[i];
            if self.filled >= n {
                let index = if self.head >= n {
                    self.head - n
                } else {
                    self.head + len - n
                };
                taps[i + 1] = self.history[index][channel] as f64;
            }
        }
        self.filled = (self.filled + 1).min(len);
        self.head = (self.head + 1) % len;
        taps
    }
}

impl Mix {
    pub fn apply(&self, input: Frame, cues: [f64; 6]) -> Frame {
        let side = self.gains.iter().zip(cues).map(|(g, x)| g * x).sum::<f64>() as f32;
        [
            (input[0] + side) * self.trim as f32,
            (input[1] - side) * self.trim as f32,
        ]
    }
}
