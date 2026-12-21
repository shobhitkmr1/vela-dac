//! The player and optional 64-bit APO plug-in share the same zero-lookahead kernel.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Params {
    pub bass: f32,
    pub loudness: f32,
    pub limit: bool,
}
impl Params {
    pub fn active(self) -> bool {
        self.bass > 0. || self.loudness > 0. || self.limit
    }
}

#[derive(Clone)]
pub struct Dynamics {
    low: [f32; 2],
    mid: [f32; 2],
    energy: f32,
    bass_energy: f32,
    gain: f32,
    bass_alpha: f32,
    high_alpha: f32,
    attack: f32,
    release: f32,
    recovery: f32,
}
impl Dynamics {
    pub fn new(rate: f32) -> Self {
        let alpha = |hz: f32| 1. - (-std::f32::consts::TAU * hz / rate).exp();
        Self {
            low: [0.; 2],
            mid: [0.; 2],
            energy: 0.,
            bass_energy: 0.,
            gain: 1.,
            bass_alpha: alpha(98.),
            high_alpha: alpha(4600.),
            attack: 1. - (-1. / (0.012 * rate)).exp(),
            release: 1. - (-1. / (0.26 * rate)).exp(),
            recovery: 1. - (-1. / (0.085 * rate)).exp(),
        }
    }
    pub fn process(&mut self, mut x: [f32; 2], p: Params) -> [f32; 2] {
        if !p.active() {
            return x;
        }
        if !x.iter().all(|s| s.is_finite()) {
            return [0.; 2];
        }
        if p.bass > 0. || p.loudness > 0. {
            let mut lo = 0.;
            let mut full = 0.;
            for (i, &sample) in x.iter().enumerate() {
                self.low[i] += self.bass_alpha * (sample - self.low[i]);
                self.mid[i] += self.high_alpha * (sample - self.mid[i]);
                lo += self.low[i] * self.low[i] * 0.5;
                full += sample * sample * 0.5;
            }
            let follow = |v: f32, target: f32| {
                (v + (target - v)
                    * if target > v {
                        self.attack
                    } else {
                        self.release
                    })
                .max(1e-20)
            };
            self.energy = follow(self.energy, full);
            self.bass_energy = follow(self.bass_energy, lo);
            // Stereo-linked shelves. Reduce both as the program becomes dense.
            let quiet = p.loudness / (1. + self.energy * 180.);
            let boost = 0.55 * p.bass / (1. + self.bass_energy * 115.) + 0.34 * quiet;
            for (i, sample) in x.iter_mut().enumerate() {
                *sample += boost * self.low[i] + 0.19 * quiet * (*sample - self.mid[i]);
            }
        }
        if p.limit {
            let peak = x[0].abs().max(x[1].abs());
            let desired = 0.8912509 / peak.max(0.8912509);
            self.gain = (self.gain + (1. - self.gain) * self.recovery).min(desired);
            x = x.map(|v| v * self.gain);
        }
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stereo_linked_limiter_and_recovery() {
        let mut d = Dynamics::new(48000.);
        let p = Params {
            limit: true,
            ..Params::default()
        };
        let y = d.process([2., -0.5], p);
        assert!((y[0] - 0.8912509).abs() < 1e-6);
        assert_eq!(y[1] * -4., y[0]);
        assert!(d.process([0.1; 2], p)[0] < 0.06);
        for _ in 0..48000 {
            d.process([0.; 2], p);
        }
        assert!(d.process([0.1; 2], p)[0] > 0.099);
    }
    #[test]
    fn less_lift_on_dense_material() {
        for p in [
            Params {
                bass: 1.,
                ..Params::default()
            },
            Params {
                loudness: 1.,
                ..Params::default()
            },
        ] {
            let gain = |level: f32| {
                let mut d = Dynamics::new(48000.);
                let mut y = 0.;
                for i in 0..48000 {
                    y = d.process(
                        [level * (std::f32::consts::TAU * 50. * i as f32 / 48000.).cos(); 2],
                        p,
                    )[0];
                }
                y / level
            };
            assert!(gain(0.01) > gain(0.8) + 0.2);
        }
    }
}
