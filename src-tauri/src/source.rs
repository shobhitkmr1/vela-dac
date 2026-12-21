use crate::{dsp::Frame, engine::Signals};
use anyhow::{ensure, Context, Result};
use ringbuf::{traits::*, HeapProd};
use serde::Serialize;
use std::{
    f64::consts::{PI, TAU},
    fs::File,
    io::ErrorKind,
    path::Path,
    sync::atomic::Ordering::*,
    thread,
    time::Duration,
};
use symphonia::core::{
    audio::SampleBuffer,
    codecs::Decoder,
    errors::Error,
    formats::{FormatReader, SeekMode, SeekTo},
    io::MediaSourceStream,
    probe::Hint,
    units::Time,
};

#[derive(Serialize)]
pub struct Track {
    name: String,
    duration: f64,
    rate: u32,
    bits: Option<u32>,
    channels: Option<usize>,
}
pub struct FileSource {
    reader: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    id: u32,
    pub track: Track,
}
impl FileSource {
    pub fn open(path: &Path) -> Result<Self> {
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|x| x.to_str()) {
            hint.with_extension(ext);
        }
        let source = MediaSourceStream::new(Box::new(File::open(path)?), Default::default());
        let reader = symphonia::default::get_probe()
            .format(&hint, source, &Default::default(), &Default::default())?
            .format;
        let audio = reader.default_track().context("No audio track")?;
        let id = audio.id;
        let params = &audio.codec_params;
        let rate = params.sample_rate.context("Unknown sample rate")?;
        ensure!(
            (8000..=768000).contains(&rate),
            "Unsupported file sample rate"
        );
        let decoder = symphonia::default::get_codecs().make(params, &Default::default())?;
        let duration = params
            .n_frames
            .map(|frames| {
                if let Some(tb) = params.time_base {
                    let t = tb.calc_time(frames);
                    t.seconds as f64 + t.frac
                } else {
                    frames as f64 / rate as f64
                }
            })
            .unwrap_or(0.);
        let track = Track {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            duration,
            rate,
            bits: params.bits_per_sample,
            channels: params.channels.map(|c| c.count()),
        };
        Ok(Self {
            reader,
            decoder,
            id,
            track,
        })
    }

    pub fn decode(
        mut self,
        seconds: f64,
        rate: u32,
        mut output: HeapProd<Frame>,
        state: &Signals,
    ) -> Result<()> {
        let mut skip = 0;
        if seconds > 0. {
            let s = self.reader.seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: Time::from(seconds),
                    track_id: Some(self.id),
                },
            )?;
            self.decoder.reset();
            let delta = s.required_ts.saturating_sub(s.actual_ts);
            skip = if let Some(tb) = self.decoder.codec_params().time_base {
                let t = tb.calc_time(delta);
                ((t.seconds as f64 + t.frac) * self.track.rate as f64).round() as usize
            } else {
                delta as usize
            };
        }
        let mut resampler = (rate != self.track.rate).then(|| Sinc::new(self.track.rate, rate));
        let mut frames = Vec::<Frame>::new();
        let mut converted = Vec::new();
        let mut layout = None;
        let mut surround = None;
        while !state.cancel.load(Relaxed) {
            let packet = match self.reader.next_packet() {
                Err(Error::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => break,
                other => other?,
            };
            if packet.track_id() != self.id {
                continue;
            }
            let buf = self.decoder.decode(&packet)?;
            let spec = *buf.spec();
            let channels = spec.channels.count();
            ensure!(
                matches!(channels, 1 | 2 | 6 | 8)
                    && spec.rate == self.track.rate
                    && layout.is_none_or(|old| old == spec.channels),
                "Select a fixed-layout mono, stereo, 5.1 or 7.1 file"
            );
            if layout.is_none() {
                layout = Some(spec.channels);
                if channels > 2 {
                    surround = Some(crate::dsp::Surround::new(spec.channels, spec.rate)?);
                }
            }
            let mut scratch = SampleBuffer::<f32>::new(buf.capacity() as u64, spec);
            scratch.copy_interleaved_ref(buf);
            frames.clear();
            for x in scratch.samples().chunks_exact(channels) {
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                frames.push(
                    surround
                        .as_mut()
                        .map_or([x[0], x[channels - 1]], |s| s.process(x)),
                );
            }
            if let Some(convert) = &mut resampler {
                convert.push(&frames, &mut converted);
                push(&mut output, &converted, state);
            } else {
                push(&mut output, &frames, state);
            }
        }
        if let Some(convert) = &mut resampler {
            convert.push(&[[0.; 2]; HALF], &mut converted);
            push(&mut output, &converted, state);
        }
        Ok(())
    }
}

fn push(output: &mut HeapProd<Frame>, mut data: &[Frame], state: &Signals) {
    while !data.is_empty() && !state.cancel.load(Relaxed) {
        let n = output.push_slice(data);
        data = &data[n..];
        if n == 0 {
            thread::sleep(Duration::from_millis(2));
        }
    }
}

// Fixed-ratio polyphase conversion runs on the decoder worker. The phase
// accumulator uses integer source / destination ticks to avoid clock drift.
const HALF: usize = 48;
const PHASES: usize = 512;
struct Sinc {
    table: Vec<[f32; HALF * 2]>,
    data: Vec<Frame>,
    time: u64,
    step: u64,
    scale: u64,
}
impl Sinc {
    fn new(input: u32, output: u32) -> Self {
        let cutoff = 0.94 * (output as f64 / input as f64).min(1.);
        let table = (0..PHASES)
            .map(|phase| {
                let mut h = [0.; HALF * 2];
                for (i, x) in h.iter_mut().enumerate() {
                    let t = i as f64 - (HALF - 1) as f64 - phase as f64 / PHASES as f64;
                    let w = 0.42
                        + 0.5 * (PI * t / HALF as f64).cos()
                        + 0.08 * (TAU * t / HALF as f64).cos();
                    *x = if t == 0. {
                        cutoff
                    } else {
                        w * (PI * cutoff * t).sin() / (PI * t)
                    };
                }
                let sum = h.iter().sum::<f64>();
                h.map(|x| (x / sum) as f32)
            })
            .collect();
        Self {
            table,
            data: vec![[0.; 2]; HALF - 1],
            time: 0,
            step: input.into(),
            scale: output.into(),
        }
    }
    fn push(&mut self, samples: &[Frame], out: &mut Vec<Frame>) {
        self.data.extend_from_slice(samples);
        out.clear();
        loop {
            let index = (self.time / self.scale) as usize;
            if index + 2 * HALF > self.data.len() {
                break;
            }
            let phase = (self.time % self.scale * PHASES as u64 / self.scale) as usize;
            let mut acc = [0.; 2];
            for (x, h) in self.data[index..].iter().zip(&self.table[phase]) {
                acc[0] += x[0] * h;
                acc[1] += x[1] * h;
            }
            out.push(acc);
            self.time += self.step;
        }
        let n = ((self.time / self.scale) as usize).min(self.data.len());
        self.data.drain(..n);
        self.time -= n as u64 * self.scale;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decode_and_seek_pcm_file() {
        use std::io::Write;
        let mut wav = Vec::new();
        let rate = 44100_u32;
        let frames = 4410_u32;
        wav.extend(b"RIFF");
        wav.extend((36 + frames * 4).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16_u32.to_le_bytes());
        wav.extend([1, 0, 2, 0]);
        wav.extend(rate.to_le_bytes());
        wav.extend((rate * 4).to_le_bytes());
        wav.extend([4, 0, 16, 0]);
        wav.extend(b"data");
        wav.extend((frames * 4).to_le_bytes());
        for i in 0..frames {
            wav.extend((i as i16).to_le_bytes());
            wav.extend((-(i as i16)).to_le_bytes());
        }
        let path = std::env::temp_dir().join(format!("vela-test-{}.wav", std::process::id()));
        File::create_new(&path).unwrap().write_all(&wav).unwrap();
        let (tx, mut rx) = ringbuf::HeapRb::new(8192).split();
        let file = FileSource::open(&path).unwrap();
        assert_eq!(file.track.rate, rate);
        assert_eq!(file.track.bits, Some(16));
        let result = file.decode(0.05, rate, tx, &Signals::default());
        std::fs::remove_file(&path).unwrap();
        result.unwrap();
        assert_eq!(rx.occupied_len(), 2205);
        let first = rx.try_pop().unwrap();
        assert!((first[0] - 2205. / 32768.).abs() < 1e-6);
        assert_eq!(first[0], -first[1]);
    }
    #[test]
    fn resampler_length_and_channels() {
        let mut sinc = Sinc::new(44100, 48000);
        let mut out = vec![];
        let mut count = 0;
        for _ in 0..10 {
            sinc.push(&[[0.5, -0.25]; 441], &mut out);
            assert!((out[150][0] - 0.5).abs() < 1e-5);
            assert!((out[150][1] + 0.25).abs() < 1e-5);
            count += out.len();
        }
        sinc.push(&[[0.; 2]; HALF], &mut out);
        assert_eq!(out.len() + count, 4800);
    }
}
