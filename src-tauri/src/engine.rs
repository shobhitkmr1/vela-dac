use crate::{
    devices::Mode,
    dsp::{Frame, Plan, Processor, Settings},
    monitor::{Analyzer, Reading},
    source::FileSource,
};
use anyhow::{ensure, Context, Result};
use ringbuf::{traits::*, HeapCons, HeapProd, HeapRb};
use serde::{Deserialize, Serialize};
use std::{
    f64::consts::TAU,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[derive(Clone, Deserialize)]
pub struct Request {
    pub mode: Mode,
    pub id: String,
    pub rate: u32,
    pub bits: u16,
    pub offset: f64,
    pub tone: Option<u32>,
    pub settings: Settings,
}

#[derive(Default)]
pub struct Signals {
    pub cancel: AtomicBool,
    pub finished: AtomicBool,
    eof: AtomicBool,
    ended: AtomicBool,
    pub buffer: AtomicU32,
    frames: AtomicU64,
    peaks: [AtomicU32; 2],
    work: AtomicU64,
    rendered: AtomicU64,
    pub underruns: AtomicU32,
    error: Mutex<Option<String>>,
}
impl Signals {
    fn fail(&self, e: anyhow::Error) {
        *self.error.lock().unwrap() = Some(format!("{e:#}"));
        self.cancel.store(true, Release);
    }
}

#[derive(Default, Serialize)]
pub struct Status {
    playing: bool,
    position: f64,
    peaks: Frame,
    buffer: u32,
    analysis: Reading,
    load: Option<f64>,
    underruns: u32,
    error: Option<String>,
}

struct Session {
    state: Arc<Signals>,
    worker: Option<JoinHandle<()>>,
    changes: HeapProd<Plan>,
    meter: HeapCons<Frame>,
    analyzer: Analyzer,
    rate: u32,
    offset: f64,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.state.cancel.store(true, Release);
        // Join before opening another exclusive or single-client driver.
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
#[derive(Default)]
pub struct Engine {
    pub file: Mutex<Option<PathBuf>>,
    session: Mutex<Option<Session>>,
}

impl Engine {
    pub fn start(&self, req: Request) -> Result<()> {
        ensure!(
            req.offset.is_finite() && (0.0..=864000.).contains(&req.offset),
            "Invalid offset"
        );
        let rate = req.rate;
        let offset = req.offset;
        let plan = req.settings.prepare(rate)?;
        let source = if let Some(hz) = req.tone {
            ensure!([0, 100, 440, 1000].contains(&hz), "Invalid test tone");
            None
        } else {
            let path = self
                .file
                .lock()
                .unwrap()
                .clone()
                .context("Open a local file first")?;
            Some(FileSource::open(&path)?)
        };
        let mut guard = self.session.lock().unwrap();
        guard.take();
        let state = Arc::new(Signals::default());
        let signals = state.clone();
        let (changes, plans) = HeapRb::<Plan>::new(64).split();
        let (tap, meter, analyzer) = Analyzer::pair(rate);
        let worker = thread::Builder::new()
            .name("Vela output".into())
            .spawn(move || {
                let (producer, audio) = HeapRb::<Frame>::new((rate / 2) as usize).split();
                let decoder = source.map(|file| {
                    let state = signals.clone();
                    thread::spawn(move || {
                        if let Err(e) = file.decode(offset, rate, producer, &state) {
                            state.fail(e);
                        }
                        state.eof.store(true, Release);
                    })
                });
                while decoder.is_some()
                    && audio.occupied_len() < 2048
                    && !signals.eof.load(Acquire)
                    && !signals.cancel.load(Acquire)
                {
                    thread::sleep(Duration::from_millis(1));
                }
                let renderer = Renderer {
                    audio,
                    tap,
                    started: Instant::now(),
                    plans,
                    processor: Processor::new(plan, rate),
                    state: signals.clone(),
                    tone: req.tone,
                    beat: (req.tone == Some(0)).then(|| beat_loop(rate)),
                    rate,
                    position: (offset * rate as f64) as u64,
                    origin: (offset * rate as f64) as u64,
                    tail: 0,
                    peaks: [0.; 2],
                    starved: false,
                };
                if !signals.cancel.load(Acquire) {
                    let result = match req.mode {
                        Mode::Asio => crate::asio::run(&req, renderer),
                        _ => crate::wasapi::run(&req, renderer),
                    };
                    if let Err(e) = result {
                        signals.fail(e);
                    }
                }
                signals.cancel.store(true, Release);
                if let Some(handle) = decoder {
                    let _ = handle.join();
                }
                signals.finished.store(true, Release);
            })?;
        *guard = Some(Session {
            state,
            worker: Some(worker),
            changes,
            analyzer,
            meter,
            rate,
            offset,
        });
        Ok(())
    }
    pub fn update(&self, settings: Settings) -> Result<()> {
        if let Some(s) = self.session.lock().unwrap().as_mut() {
            if s.worker.as_ref().is_some_and(|w| !w.is_finished())
                && s.changes.try_push(settings.prepare(s.rate)?).is_err()
            {
                anyhow::bail!("The audio driver is not accepting changes");
            }
        }
        Ok(())
    }
    pub fn stop(&self) {
        self.session.lock().unwrap().take();
    }
    pub fn status(&self) -> Status {
        let mut guard = self.session.lock().unwrap();
        let Some(s) = guard.as_mut() else {
            return Status::default();
        };
        let state = &s.state;
        let playing =
            s.worker.as_ref().is_some_and(|w| !w.is_finished()) && !state.finished.load(Acquire);
        let error = state.error.lock().unwrap().clone().or_else(|| {
            (!playing && !state.finished.load(Acquire))
                .then(|| "The audio worker exited unexpectedly".into())
        });
        let count = state.rendered.swap(0, Relaxed);
        let work = state.work.swap(0, Relaxed);
        Status {
            analysis: s.analyzer.read(&mut s.meter),
            load: (count > 0).then(|| work as f64 * s.rate as f64 / (count as f64 * 1e7)),
            playing,
            error,
            position: s.offset + state.frames.load(Relaxed) as f64 / s.rate as f64,
            peaks: std::array::from_fn(|i| f32::from_bits(state.peaks[i].swap(0, Relaxed))),
            buffer: state.buffer.load(Relaxed),
            underruns: state.underruns.load(Relaxed),
        }
    }
}

// Two bars of original percussion and stereo plucks. Prepare once before
// starting the driver so the audio callback only reads the loop.
fn beat_loop(rate: u32) -> Vec<Frame> {
    let sin = |cycles: f64| (TAU * cycles).sin();
    (0..rate * 2)
        .map(|i| {
            let time = i as f64 / rate as f64;
            let tap = (time * 8.) as usize;
            let t = time - tap as f64 / 8.;
            let beat = time % 0.5;
            let kick =
                0.015 * (-10. * beat).exp() * sin(54. * beat + 2.2 * (1. - (-45. * beat).exp()));
            let snare = if tap % 8 == 4 {
                0.006 * (-38. * t).exp() * sin(182. * t + 0.5 * sin(2301. * t))
            } else {
                0.
            };
            let hat = if tap % 2 == 1 {
                0.004 * (-95. * t).exp() * sin(3650. * t + 1.5 * sin(2013. * t))
            } else {
                0.
            };
            let note = [330., 494., 392., 587.][tap / 4];
            let pluck = if tap % 4 == 2 {
                0.009 * (-32. * t).exp() * sin(note * t + 0.45 * sin(2. * note * t))
            } else {
                0.
            };
            let pan = if tap % 8 < 4 { 0.12 } else { 0.88 };
            let finish = ((0.125 - t) * 400.).min(1.);
            [pan, 1. - pan].map(|p| {
                ((kick + (snare + p * hat + (1. - p) * pluck) * finish)
                    * ((0.5 - beat) * 400.).min(1.)) as f32
            })
        })
        .collect()
}

pub struct Renderer {
    started: Instant,
    tap: HeapProd<Frame>,
    audio: HeapCons<Frame>,
    plans: HeapCons<Plan>,
    processor: Processor,
    pub state: Arc<Signals>,
    tone: Option<u32>,
    beat: Option<Vec<Frame>>,
    rate: u32,
    position: u64,
    origin: u64,
    tail: u32,
    peaks: Frame,
    starved: bool,
}
impl Renderer {
    pub fn begin(&mut self) {
        self.started = Instant::now();
        let mut last = None;
        while let Some(next) = self.plans.try_pop() {
            last = Some(next);
        }
        if let Some(plan) = last {
            self.processor.update(plan);
        }
        self.peaks = [0.; 2];
        self.starved = false;
    }
    pub fn frame(&mut self) -> Frame {
        let sample = if let Some(hz) = self.tone {
            let t = self.position as f64 / self.rate as f64;
            if t >= 15. {
                None
            } else if let Some(beat) = &self.beat {
                Some(beat[self.position as usize % beat.len()])
            } else {
                let env = (t.min(15. - t) * 100.).clamp(0., 1.);
                Some([(env * 0.0316227766 * (TAU * t * hz as f64).sin()) as f32; 2])
            }
        } else {
            self.audio.try_pop()
        };
        if sample.is_some() {
            self.position += 1;
        } else if self.tone.is_some() || self.state.eof.load(Acquire) {
            self.tail += 1;
            if self.tail > 257 + self.rate / 50 + self.state.buffer.load(Relaxed) * 2 {
                self.state.ended.store(true, Release);
            }
        } else {
            self.starved = true;
        }
        let y = self.processor.process(sample.unwrap_or([0.; 2]));
        let _ = self.tap.try_push(y);
        self.peaks[0] = self.peaks[0].max(y[0].abs());
        self.peaks[1] = self.peaks[1].max(y[1].abs());
        y
    }
    pub fn end(&self, n: u32) {
        self.state
            .work
            .fetch_add(self.started.elapsed().as_nanos() as u64, Relaxed);
        self.state.rendered.fetch_add(n as u64, Relaxed);
        self.state
            .frames
            .store(self.position - self.origin, Relaxed);
        if self.starved {
            self.state.underruns.fetch_add(1, Relaxed);
        }
        for (peak, value) in self.state.peaks.iter().zip(self.peaks) {
            peak.fetch_max(value.to_bits(), Relaxed);
        }
    }
}
impl Signals {
    pub fn done(&self) -> bool {
        self.cancel.load(Acquire) || self.ended.load(Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn demo_has_stereo_cues_and_conservative_peak() {
        let samples = beat_loop(48000);
        assert!(samples
            .iter()
            .all(|s| s[0].abs() < 0.03163 && s[1].abs() < 0.03163));
        assert!(samples.iter().any(|s| s[0] - s[1] > 0.005));
        assert!(samples.iter().any(|s| s[1] - s[0] > 0.005));
        assert_eq!(samples[0], [0.; 2]);
    }

    #[test]
    #[ignore = "Opens a silent shared-mode stream on the default Windows output"]
    fn silent_shared_stream() {
        check_stream(Mode::Shared)
    }

    #[test]
    #[ignore = "Temporarily opens an idle USB DAC in exclusive mode"]
    fn silent_exclusive_stream() {
        check_stream(Mode::Exclusive)
    }
    fn check_stream(mode: Mode) {
        let device = crate::devices::scan()
            .unwrap()
            .devices
            .into_iter()
            .find(|d| d.default)
            .unwrap();
        let mut format = device.mix.unwrap();
        if mode == Mode::Exclusive {
            use windows::Win32::{Media::Audio::*, System::Com::CLSCTX_ALL};
            let _com = crate::devices::Apartment::open().unwrap();
            let endpoint = crate::devices::device(&device.id).unwrap();
            assert!(device.usb, "Requires an idle USB DAC as default");
            unsafe {
                let manager: IAudioSessionManager2 = endpoint.Activate(CLSCTX_ALL, None).unwrap();
                let list = manager.GetSessionEnumerator().unwrap();
                for i in 0..list.GetCount().unwrap() {
                    assert!(
                        list.GetSession(i).unwrap().GetState().unwrap() != AudioSessionStateActive,
                        "Active session present. Skipping exclusive access."
                    );
                }
            }
            format.bits = 24;
        }
        let settings = serde_json::from_value(json!({
            "muted":true, "volume":0., "bypass":false, "eq":true,
            "bands":vec![json!({"hz":1000,"gain":-0.2,"shape":"bell","enabled":true,"q":1.0});10],
            "pass":"low","method":"fir","cutoff":3000,"preamp":-4,"width":1,"balance":0
        }))
        .unwrap();
        let engine = Engine::default();
        engine
            .start(Request {
                mode,
                id: device.id,
                rate: format.rate,
                bits: format.bits,
                offset: 14.,
                tone: Some(440),
                settings,
            })
            .unwrap();
        let mut peak = 0_f32;
        for _ in 0..100 {
            thread::sleep(Duration::from_millis(50));
            let status = engine.status();
            peak = peak.max(status.peaks[0]).max(status.peaks[1]);
            if !status.playing {
                break;
            }
        }
        let status = engine.status();
        println!(
            "{} | {} Hz | {} frames | {} s | peak {} | {} underruns",
            device.name, format.rate, status.buffer, status.position, peak, status.underruns
        );
        assert!(status.error.is_none(), "{:?}", status.error);
        assert!(!status.playing && status.position >= 14.99);
        assert_eq!(peak, 0.);
        assert_eq!(status.underruns, 0);
    }
}
