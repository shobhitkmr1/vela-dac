use crate::{
    devices::{Format, RATES},
    engine::{Renderer, Request},
};
use anyhow::{anyhow, ensure, Context, Result};
use maolan_asio::{com, stream::event, Driver, SampleType, StreamConfig};
use std::{
    sync::{atomic::Ordering::Relaxed, Mutex},
    thread,
    time::Duration,
};

static HOST: Mutex<()> = Mutex::new(());

fn with_driver<T>(name: &str, f: impl FnOnce(&mut Driver) -> Result<T>) -> Result<T> {
    let _lock = HOST
        .try_lock()
        .map_err(|_| anyhow!("Stop ASIO playback before opening a driver"))?;
    let info = maolan_asio::drivers()?
        .into_iter()
        .find(|d| d.name == name)
        .context("ASIO driver unavailable")?;
    let guard =
        com::initialize().map_err(|e| anyhow!("ASIO COM initialization failed ({:X})", e.0))?;
    let mut driver = Driver::open(&info, &guard)?;
    ensure!(
        driver.channels()?.1 >= 2,
        "ASIO outputs 1 and 2 are required"
    );
    f(&mut driver)
}
fn layout(driver: &Driver) -> Result<Format> {
    use SampleType::*;
    let t = driver.channel_info(0, false)?.sample_type;
    ensure!(
        t == driver.channel_info(1, false)?.sample_type,
        "ASIO output formats differ"
    );
    let container = t.size_bytes().context("Unsupported ASIO format")? as u16 * 8;
    let bits = match t {
        Int32Lsb16 | Int32Msb16 => 16,
        Int32Lsb18 | Int32Msb18 => 18,
        Int32Lsb20 | Int32Msb20 => 20,
        Int32Lsb24 | Int32Msb24 => 24,
        _ => container,
    };
    Ok(Format {
        rate: driver.sample_rate()? as u32,
        bits,
        container,
        float: matches!(t, Float32Lsb | Float32Msb | Float64Lsb | Float64Msb),
        channels: 2,
    })
}
pub fn formats(name: &str) -> Result<Vec<Format>> {
    with_driver(name, |d| {
        let f = layout(d)?;
        let mut list: Vec<_> = RATES
            .into_iter()
            .filter(|r| d.can_sample_rate(*r as f64))
            .map(|rate| Format { rate, ..f })
            .collect();
        list.sort_by_key(|item| (item.rate != f.rate, item.rate));
        Ok(list)
    })
}
pub fn panel(name: &str) -> Result<()> {
    with_driver(name, |d| Ok(d.control_panel()?))
}
pub fn run(req: &Request, mut r: Renderer) -> Result<()> {
    with_driver(&req.id, |driver| {
        let state = r.state.clone();
        ensure!(
            layout(driver)?.bits == req.bits,
            "Recheck the driver sample format"
        );
        let config = StreamConfig {
            sample_rate: req.rate as f64,
            buffer_size: driver.buffer_sizes()?.preferred.max(1) as usize,
            num_inputs: 0,
            num_outputs: 2,
        };
        let mut stream = driver.stream(&config, move |mut ctx| {
            r.begin();
            for i in 0..ctx.frames() {
                let [l, right] = r.frame();
                ctx.output(0)[i] = l;
                ctx.output(1)[i] = right;
            }
            r.end(ctx.frames() as u32);
        })?;
        state.buffer.store(stream.buffer_size as u32, Relaxed);
        stream.start()?;
        while !state.done() {
            thread::sleep(Duration::from_millis(10));
            let flags = stream.take_events();
            ensure!(
                flags
                    & (event::RESET_REQUESTED
                        | event::BUFFER_SIZE_CHANGED
                        | event::SAMPLE_RATE_CHANGED)
                    == 0,
                "ASIO configuration changed. Check the format and restart playback."
            );
            if flags & (event::RESYNC_REQUESTED | event::OVERLOAD) != 0 {
                state.underruns.fetch_add(1, Relaxed);
            }
        }
        stream.stop()?;
        Ok(())
    })
}
