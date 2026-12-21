//! Vela Dynamics. Stereo float VST 2.4 ABI for the optional Equalizer APO path.
//! The host owns the lifecycle and stream buffers. There is one DSP per instance.
#[path = "../src/dsp/dynamics.rs"]
mod dynamics;
use dynamics::{Dynamics, Params};
use std::{
    cell::UnsafeCell,
    ffi::c_void,
    sync::atomic::{AtomicU32, Ordering::Relaxed},
};

type Process = unsafe extern "C" fn(*mut Effect, *const *const f32, *const *mut f32, i32);
#[repr(C)]
pub struct Effect {
    magic: i32,
    dispatch: unsafe extern "C" fn(*mut Effect, i32, i32, isize, *mut c_void, f32) -> isize,
    process: Process,
    set: unsafe extern "C" fn(*mut Effect, i32, f32),
    get: unsafe extern "C" fn(*mut Effect, i32) -> f32,
    programs: i32,
    parameters: i32,
    inputs: i32,
    outputs: i32,
    flags: i32,
    reserved: [usize; 2],
    delay: i32,
    quality: [i32; 2],
    io_ratio: f32,
    object: usize,
    user: usize,
    id: i32,
    version: i32,
    replace: Process,
    double: usize,
    future: [u8; 56],
}
#[repr(C)]
struct Instance {
    effect: Effect,
    values: [AtomicU32; 3],
    rate: AtomicU32,
    running_rate: UnsafeCell<u32>,
    dsp: UnsafeCell<Dynamics>,
}
unsafe extern "C" fn set(e: *mut Effect, index: i32, v: f32) {
    if v.is_finite() && (0..3).contains(&index) {
        (*e.cast::<Instance>()).values[index as usize].store(v.clamp(0., 1.).to_bits(), Relaxed);
    }
}
unsafe extern "C" fn get(e: *mut Effect, index: i32) -> f32 {
    if !(0..3).contains(&index) {
        return 0.;
    }
    f32::from_bits((*e.cast::<Instance>()).values[index as usize].load(Relaxed))
}

unsafe extern "C" fn dispatch(
    e: *mut Effect,
    op: i32,
    index: i32,
    _value: isize,
    data: *mut c_void,
    opt: f32,
) -> isize {
    let send = |s: &[u8]| {
        if data.is_null() {
            return 0;
        }
        std::ptr::copy_nonoverlapping(s.as_ptr(), data.cast::<u8>(), s.len());
        1
    };
    match op {
        0 => 1,
        1 => {
            drop(Box::from_raw(e.cast::<Instance>()));
            1
        }
        5 | 29 | 47 => send(b"Vela\0"),
        6 => send(b"\0"),
        7 => send(format!("{:.3}\0", get(e, index)).as_bytes()),
        8 => match index {
            0 => send(b"Bass\0"),
            1 => send(b"Body\0"),
            2 => send(b"Limit\0"),
            _ => 0,
        },
        10 if (8000.0..=768000.).contains(&opt) => {
            (*e.cast::<Instance>()).rate.store(opt as u32, Relaxed);
            1
        }
        11 | 12 | 26 | 35 | 71 | 72 => 1,
        45 | 48 => send(b"Vela Dynamics\0"),
        49 => 500,
        58 => 2400,
        _ => 0,
    }
}
unsafe extern "C" fn render<const ADD: bool>(
    e: *mut Effect,
    input: *const *const f32,
    output: *const *mut f32,
    n: i32,
) {
    if n <= 0 || input.is_null() || output.is_null() {
        return;
    }
    let (l, r, yl, yr) = (*input, *input.add(1), *output, *output.add(1));
    if l.is_null() || r.is_null() || yl.is_null() || yr.is_null() {
        return;
    }
    let state = &*e.cast::<Instance>();
    let params = Params {
        bass: get(e, 0),
        loudness: get(e, 1),
        limit: get(e, 2) >= 0.5,
    };
    let rate = state.rate.load(Relaxed);
    // The host calls process on exactly one thread per effect instance.
    let dsp = &mut *state.dsp.get();
    if *state.running_rate.get() != rate {
        *dsp = Dynamics::new(rate as f32);
        *state.running_rate.get() = rate;
    }
    for i in 0..n as usize {
        let [a, b] = dsp.process([*l.add(i), *r.add(i)], params);
        if ADD {
            *yl.add(i) += a;
            *yr.add(i) += b;
        } else {
            *yl.add(i) = a;
            *yr.add(i) = b;
        }
    }
}

#[no_mangle]
pub extern "C" fn VSTPluginMain(_host: usize) -> *mut Effect {
    let effect = Effect {
        magic: i32::from_be_bytes(*b"VstP"),
        dispatch,
        process: render::<true>,
        set,
        get,
        programs: 1,
        parameters: 3,
        inputs: 2,
        outputs: 2,
        flags: 16,
        reserved: [0; 2],
        delay: 0,
        quality: [0; 2],
        io_ratio: 1.,
        object: 0,
        user: 0,
        id: i32::from_be_bytes(*b"VlD5"),
        version: 500,
        replace: render::<false>,
        double: 0,
        future: [0; 56],
    };
    Box::into_raw(Box::new(Instance {
        effect,
        values: Default::default(),
        rate: AtomicU32::new(48000),
        running_rate: UnsafeCell::new(48000),
        dsp: UnsafeCell::new(Dynamics::new(48000.)),
    }))
    .cast()
}

#[test]
fn test_host() {
    assert_eq!(std::mem::size_of::<Effect>(), 192);
    unsafe {
        let e = VSTPluginMain(0);
        let mut l = [1., 0.];
        let mut r = [0.5, 0.];
        set(e, 2, 1.);
        ((*e).replace)(
            e,
            [l.as_ptr(), r.as_ptr()].as_ptr(),
            [l.as_mut_ptr(), r.as_mut_ptr()].as_ptr(),
            2,
        );
        assert!((l[0] - 0.8912509).abs() < 1e-6);
        assert_eq!(l[0], r[0] * 2.);
        dispatch(e, 1, 0, 0, std::ptr::null_mut(), 0.);
    }
}
