use crate::{
    devices::*,
    engine::{Renderer, Request},
};
use anyhow::{ensure, Context, Result};
use std::sync::atomic::Ordering::Relaxed;
use windows::{
    core::{w, Interface},
    Win32::{Foundation::*, Media::Audio::*, System::Threading::*},
};

struct Event(HANDLE);
impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
struct Priority(Option<HANDLE>);
impl Drop for Priority {
    fn drop(&mut self) {
        if let Some(h) = self.0 {
            unsafe {
                let _ = AvRevertMmThreadCharacteristics(h);
            }
        }
    }
}

// Integer PCM is little-endian and valid bits are left-aligned in the container.
fn encode(x: f32, format: Format, bytes: &mut [u8]) {
    if format.float {
        bytes.copy_from_slice(&x.to_le_bytes());
        return;
    }
    let scale = 1_i64 << (format.bits - 1);
    let value = ((x as f64 * scale as f64).round() as i64).clamp(-scale, scale - 1);
    let pcm = ((value << (format.container - format.bits)) as i32).to_le_bytes();
    bytes.copy_from_slice(&pcm[..bytes.len()]);
}

unsafe fn fill(
    render: &IAudioRenderClient,
    n: u32,
    format: Format,
    r: &mut Renderer,
) -> Result<()> {
    if n == 0 {
        return Ok(());
    }
    let size = (format.container / 8) as usize;
    let stride = size * format.channels as usize;
    let p = render.GetBuffer(n)?;
    // WASAPI owns n contiguous interleaved frames through ReleaseBuffer.
    let buffer = std::slice::from_raw_parts_mut(p, n as usize * stride);
    r.begin();
    for bytes in buffer.chunks_exact_mut(stride) {
        let [left, right] = r.frame();
        if format.channels == 1 {
            encode((left + right) * 0.5, format, bytes);
        } else {
            encode(left, format, &mut bytes[..size]);
            encode(right, format, &mut bytes[size..size * 2]);
            bytes[size * 2..].fill(0);
        }
    }
    r.end(n);
    render.ReleaseBuffer(n, 0)?;
    Ok(())
}

// A locked engine period, older USB stack, or an enhancement can reject
// IAudioClient3. Retrying on a new IAudioClient keeps shared mode usable.
unsafe fn low_latency(c: &IAudioClient, wave: &WAVEFORMATEX) -> windows::core::Result<()> {
    let v3: IAudioClient3 = c.cast()?;
    let (mut default, mut fundamental, mut min, mut max) = (0, 0, 0, 0);
    v3.GetSharedModeEnginePeriod(wave, &mut default, &mut fundamental, &mut min, &mut max)?;
    v3.InitializeSharedAudioStream(AUDCLNT_STREAMFLAGS_EVENTCALLBACK, min, wave, None)
}

pub fn run(req: &Request, mut r: Renderer) -> Result<()> {
    let _com = Apartment::open()?;
    let d = device(&req.id).context("Output disconnected")?;
    unsafe {
        let event = Event(CreateEventW(None, false, false, None)?);
        let mut c = client(&d)?;
        let shared = req.mode == Mode::Shared;
        let (wave, format) = if shared {
            mix_format(&c)?
        } else {
            exclusive(&c, req.rate, req.bits)?
        };
        ensure!(
            format.rate == req.rate && format.bits == req.bits,
            "Windows format changed. Refresh outputs."
        );
        let mode = if shared {
            AUDCLNT_SHAREMODE_SHARED
        } else {
            AUDCLNT_SHAREMODE_EXCLUSIVE
        };
        let mut period = 0;
        if !shared {
            c.GetDevicePeriod(None, Some(&mut period))?;
        }
        let init = |c: &IAudioClient, p| {
            c.Initialize(
                mode,
                AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                p,
                p,
                &wave.Format,
                None,
            )
        };
        if shared {
            if low_latency(&c, &wave.Format).is_err() {
                drop(c);
                c = client(&d)?;
                init(&c, 0).context("Could not open the Windows shared mix")?;
            }
        } else if let Err(e) = init(&c, period) {
            if e.code() == AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED {
                let frames = c.GetBufferSize()? as i64;
                let rate = req.rate as i64;
                drop(c);
                c = client(&d)?;
                init(&c, (frames * 10_000_000 + rate / 2) / rate)?;
            } else {
                return Err(e).context(
                    "WASAPI could not open this format. Check whether the device is in use.",
                );
            }
        }
        let n = c.GetBufferSize()?;
        r.state.buffer.store(n, Relaxed);
        c.SetEventHandle(event.0)?;
        let render: IAudioRenderClient = c.GetService()?;
        let _priority = Priority(AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut 0).ok());
        fill(&render, n, format, &mut r)?;
        c.Start()?;
        while !r.state.done() {
            ensure!(
                WaitForSingleObject(event.0, 1500) == WAIT_OBJECT_0,
                "The audio endpoint stopped responding"
            );
            let available = if shared {
                n.saturating_sub(c.GetCurrentPadding()?)
            } else {
                n
            };
            fill(&render, available, format, &mut r)?;
        }
        c.Stop()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packed_pcm_limits() {
        for (bits, container, max, min) in [
            (16, 16, vec![255, 127], vec![0, 128]),
            (24, 24, vec![255, 255, 127], vec![0, 0, 128]),
            (24, 32, vec![0, 255, 255, 127], vec![0, 0, 0, 128]),
            (32, 32, vec![255, 255, 255, 127], vec![0, 0, 0, 128]),
        ] {
            let f = Format {
                rate: 96000,
                bits,
                container,
                float: false,
                channels: 2,
            };
            let mut out = vec![0; max.len()];
            encode(1., f, &mut out);
            assert_eq!(out, max);
            encode(-1., f, &mut out);
            assert_eq!(out, min);
        }
    }
}
