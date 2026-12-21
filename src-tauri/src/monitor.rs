//! Passive meters. Only the bounded producer touches the render callback.
//! A shared-output tap is created on explicit request and expires if the UI stops polling.
use crate::{devices, dsp::Frame};
use anyhow::{ensure, Result};
use ringbuf::{traits::*, HeapCons, HeapProd, HeapRb};
use serde::Serialize;
use std::{
    f32::consts::TAU,
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use windows::{core::Interface, Win32::Media::Audio::*};

#[derive(Default, Serialize, Clone)]
pub struct Reading {
    bins: Vec<f32>,
    correlation: Option<f32>,
    rms: Frame,
    peaks: Frame,
}
const BINS: usize = 96;
pub struct Analyzer {
    rate: u32,
    history: Vec<Frame>,
    head: usize,
    window: Vec<f32>,
    spectrum: Vec<Frame>,
    rotation: Vec<Frame>,
}
impl Analyzer {
    pub fn new(rate: u32) -> Self {
        let n = (rate as usize / 14).next_power_of_two().clamp(1024, 65536);
        let trig = |i: usize| (-TAU * i as f32 / n as f32).sin_cos();
        Self {
            rate,
            history: vec![[0.; 2]; n],
            head: 0,
            window: (0..n).map(|i| 0.5 - 0.5 * trig(i).1).collect(),
            spectrum: vec![[0.; 2]; n],
            rotation: (0..n / 2)
                .map(|i| {
                    let (s, c) = trig(i);
                    [c, s]
                })
                .collect(),
        }
    }
    pub fn pair(rate: u32) -> (HeapProd<Frame>, HeapCons<Frame>, Self) {
        let (tx, rx) = HeapRb::<Frame>::new((rate / 4) as usize).split();
        (tx, rx, Self::new(rate))
    }
    pub fn read(&mut self, rx: &mut HeapCons<Frame>) -> Reading {
        let count = rx.occupied_len();
        if count == 0 {
            return Reading::default();
        }
        for v in rx.pop_iter().take(count) {
            self.push(v);
        }
        self.measure()
    }
    fn push(&mut self, frame: Frame) {
        self.history[self.head] = frame.map(|s| {
            if s.is_finite() {
                s.clamp(-32., 32.)
            } else {
                0.
            }
        });
        self.head = (self.head + 1) & (self.history.len() - 1);
    }
    fn measure(&mut self) -> Reading {
        // Pack L and R as real and imaginary input. Combining conjugate bin
        // powers avoids losing anti-phase material to a mono downmix.
        let n = self.history.len();
        let mut result = Reading {
            bins: vec![-100.; BINS],
            ..Default::default()
        };
        let f = &mut self.spectrum;
        let mut cross = 0.;
        let mut energy = [0.; 2];
        for i in 0..n {
            let pair = self.history[(self.head + i) & (n - 1)];
            cross += pair[0] * pair[1];
            for c in 0..2 {
                result.peaks[c] = result.peaks[c].max(pair[c].abs());
                energy[c] += pair[c] * pair[c];
            }
            let reverse = i.reverse_bits() >> (usize::BITS - n.trailing_zeros());
            f[reverse] = pair.map(|s| s * self.window[i]);
        }
        result.rms = energy.map(|v| (v / n as f32).sqrt());
        let denom = (energy[0] * energy[1]).sqrt();
        if denom > 1e-10 {
            result.correlation = Some((cross / denom).clamp(-1., 1.));
        }
        let mut len = 2;
        while len <= n {
            for chunk in f.chunks_exact_mut(len) {
                for j in 0..len / 2 {
                    let [c, s] = self.rotation[j * n / len];
                    let [re, im] = chunk[j + len / 2];
                    let (a, b) = (re * c - im * s, re * s + im * c);
                    let [x, y] = chunk[j];
                    chunk[j] = [x + a, y + b];
                    chunk[j + len / 2] = [x - a, y - b];
                }
            }
            len *= 2;
        }
        for (i, bin) in result.bins.iter_mut().enumerate() {
            let edge = |i| {
                (20. * 1000_f32.powf(i as f32 / BINS as f32) * n as f32 / self.rate as f32).round()
                    as usize
            };
            let start = edge(i).max(1);
            let end = edge(i + 1).max(start + 1).min(n / 2);
            let power = |[a, b]: Frame| a * a + b * b;
            let peak = (start..end)
                .map(|k| power(f[k]) + power(f[n - k]))
                .fold(0., f32::max);
            *bin = (10. * (4. * peak / (n as f32).powi(2)).log10()).clamp(-100., 32.);
        }
        result
    }
}

#[derive(Default)]
pub struct Loopback(Mutex<Option<Listener>>);
struct Listener {
    id: String,
    stop: Arc<AtomicBool>,
    latest: Arc<Mutex<Result<Reading, String>>>,
    heartbeat: Arc<Mutex<Instant>>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
impl Loopback {
    pub fn observe(&self, id: Option<String>) -> Result<Reading, String> {
        let mut current = self.0.lock().map_err(|_| "Monitor unavailable")?;
        let Some(id) = id else {
            current.take();
            return Ok(Reading::default());
        };
        if let Some(l) = current.as_ref().filter(|l| l.id == id) {
            *l.heartbeat.lock().unwrap() = Instant::now();
            let reading = l.latest.lock().unwrap().clone();
            if reading.is_err() || !l.worker.as_ref().unwrap().is_finished() {
                return reading;
            }
        }
        current.take();
        let latest = Arc::new(Mutex::new(Ok(Reading::default())));
        let stop = Arc::new(AtomicBool::new(false));
        let heartbeat = Arc::new(Mutex::new(Instant::now()));
        let mut listener = Listener {
            id: id.clone(),
            stop: stop.clone(),
            latest: latest.clone(),
            heartbeat: heartbeat.clone(),
            worker: None,
        };
        listener.worker = Some(
            thread::Builder::new()
                .name("Vela mix meter".into())
                .spawn(move || {
                    if let Err(e) = capture(&id, &latest, &stop, &heartbeat) {
                        *latest.lock().unwrap() = Err(format!("Output monitor unavailable. {e:#}"));
                    }
                })
                .map_err(|e| e.to_string())?,
        );
        *current = Some(listener);
        Ok(Reading::default())
    }
}
fn capture(
    id: &str,
    latest: &Mutex<Result<Reading, String>>,
    stop: &AtomicBool,
    heartbeat: &Mutex<Instant>,
) -> Result<()> {
    let _com = devices::Apartment::open()?;
    let d = devices::device(id)?;
    unsafe {
        let endpoint: IMMEndpoint = d.cast()?;
        ensure!(
            endpoint.GetDataFlow()? == eRender,
            "Choose a playback device"
        );
        let c = devices::client(&d)?;
        let (wave, format) = devices::mix_format(&c)?;
        ensure!(
            format.float
                && format.container == 32
                && format.channels >= 2
                && (8000..=768000).contains(&format.rate),
            "Select a floating-point stereo Windows mix"
        );
        c.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            1_000_000,
            0,
            &wave.Format,
            None,
        )?;
        let tap: IAudioCaptureClient = c.GetService()?;
        let mut analyzer = Analyzer::new(format.rate);
        let mut last = Instant::now();
        let mut received = last;
        let mut fresh = false;
        c.Start()?;
        while !stop.load(Relaxed) && heartbeat.lock().unwrap().elapsed() < Duration::from_secs(2) {
            for _ in 0..32 {
                if tap.GetNextPacketSize()? == 0 {
                    break;
                }
                let (mut data, mut count, mut flags) = (std::ptr::null_mut(), 0, 0);
                tap.GetBuffer(&mut data, &mut count, &mut flags, None, None)?;
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null();
                for i in 0..count as usize {
                    let frame = if silent {
                        [0.; 2]
                    } else {
                        let pair = data.cast::<f32>().add(i * format.channels as usize);
                        [pair.read_unaligned(), pair.add(1).read_unaligned()]
                    };
                    analyzer.push(frame);
                }
                tap.ReleaseBuffer(count)?;
                received = Instant::now();
                fresh = true;
            }
            if last.elapsed() >= Duration::from_millis(48) {
                if fresh {
                    let value = analyzer.measure();
                    *latest.lock().unwrap() = Ok(value);
                    fresh = false;
                } else if received.elapsed() > Duration::from_millis(140) {
                    analyzer.history.fill([0.; 2]);
                    *latest.lock().unwrap() = Ok(Reading::default());
                }
                last = Instant::now();
            }
            thread::sleep(Duration::from_millis(8));
        }
        c.Stop()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spectrum_and_phase() {
        for rate in [44100, 48000, 384000] {
            let mut m = Analyzer::new(rate);
            assert!(m.measure().correlation.is_none());
            for sign in [-1., 1.] {
                for i in 0..m.history.len() {
                    let v = 0.5 * (TAU * 1000. * i as f32 / rate as f32).sin();
                    m.push([v, sign * v]);
                }
                let result = m.measure();
                let (k, v) = result
                    .bins
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.total_cmp(b.1))
                    .unwrap();
                assert!(
                    (53..=55).contains(&k) && (*v + 6.).abs() < 1.6,
                    "{rate} Hz, bin {k}, {v} dB"
                );
                assert!((sign - result.correlation.unwrap()).abs() < 1e-5);
            }
        }
    }
}
