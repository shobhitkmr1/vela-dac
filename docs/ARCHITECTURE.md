# Architecture

Vela separates a React/TypeScript frontend, a lock-free Rust native audio engine, an Equalizer APO profile writer, and a dependency-free VST dynamics plug-in compiled from shared DSP code.

```mermaid
flowchart TB
    subgraph UI["Frontend (src/)"]
        Main["main.tsx · Output · Equalizer · Spatial · Studio · Filters"]
        State["useAudio.ts · model.ts · correction.ts"]
        AudioShim["audio.ts · spatialAudio.ts (Web Audio preview)"]
    end

    subgraph Shared["Shared Data"]
        SpatialCfg["src/spatial.json"]
    end

    subgraph Native["Native Backend (src-tauri/src/)"]
        IPC["main.rs · taskbar.rs"]
        Engine["engine.rs (Render Thread + Control Queue)"]
        Source["source.rs (Symphonia + 96-tap Sinc)"]
        DSP["dsp.rs · dsp/studio.rs · dsp/spatial.rs · dsp/dynamics.rs"]
        Backends["devices.rs · wasapi.rs · asio.rs · hardware.rs"]
        Monitor["monitor.rs (FFT + WASAPI Loopback)"]
        APO["apo.rs · apo/preset.rs · apo/preset/notifications.rs"]
    end

    subgraph Plugin["Standalone Plug-in (src-tauri/plugin/)"]
        DLL["VelaDynamics050.dll"]
    end

    Main --> State --> AudioShim
    AudioShim -->|"Tauri IPC"| IPC
    SpatialCfg --> AudioShim
    SpatialCfg --> DSP
    SpatialCfg --> APO
    IPC --> Engine
    IPC --> Backends
    IPC --> APO
    Source --> Engine --> DSP --> Backends
    Engine --> Monitor
    APO -.->|"Config + WAV impulses"| DLL
```

## Frontend (`src/`)

- `src/useAudio.ts` manages the route, device refresh, transport, presets, and settings.
- `src/audio.ts` separates native Tauri IPC calls from the Web Audio browser preview.
- `src/model.ts` implements shared state types, DSP recall/bypass helpers, and the chart's transfer functions.
- `src/correction.ts` parses and validates AutoEq `ParametricEQ.txt` headphone profiles.
- `src/spatial.json` provides the same headphone design to the native Rust processor, the Equalizer APO writer, and the browser preview.

## Native Backend (`src-tauri/src/`)

| Module | Responsibility |
| --- | --- |
| `apo/preset.rs` | Owns the device-scoped preset. A worker handles [Windows audio endpoint notifications](https://learn.microsoft.com/en-us/windows/win32/api/mmdeviceapi/nn-mmdeviceapi-immnotificationclient) away from the audio callback. A connection counter protects a newly restored profile from stale queued edits. |
| `apo.rs` | Detects the Audiocular Spark by USB VID/PID and Windows endpoint, checks the post-mix effect, renders the DSP profile, and publishes the device-scoped configuration. Shared Spark playback delegates the DSP pass to Windows — no virtual cable, second rendering stream, audio capture, or background Vela process is needed. |
| `devices.rs` | Owns Windows COM discovery, PnP ancestry identification, endpoint volume, and exclusive PCM format probing. |
| `wasapi.rs` | Requests the minimum shared period through `IAudioClient3` and falls back to standard shared initialization when necessary. Exclusive mode handles aligned device periods. The event-driven renderer requests the Pro Audio MMCSS profile. |
| `asio.rs` | Uses [maolan-asio](https://docs.rs/maolan-asio/0.0.1/maolan_asio/) and serializes access to driver instances. Drivers that need special host windows or proprietary initialization may be incompatible. |
| `source.rs` | Decodes audio files with Symphonia and converts sample rates with a 96-tap polyphase windowed-sinc interpolator. A worker fills a bounded stereo queue. Audio samples stay native. |
| `engine.rs` | Owns the session, driver thread, control queue, meters, and playback position. The render path has no file reads, UI calls, or application mutexes. Underflow counters record missing decoder data and ASIO overload or resynchronization events. |
| `dsp.rs` | Designs filter plans outside the callback. Double-precision biquads use a transposed direct form. The linear-phase FIR uses a symmetric 257-tap Blackman-windowed impulse response (low cutoffs have limited selectivity at high rates). Changes crossfade for 5 ms. |
| `dsp/spatial.rs` | Preallocates its delay history and shares it between both sides of an edit crossfade. |
| `dsp/studio.rs` | Designs the mid/side and binaural filters for both the local and Windows paths. The file decoder also uses its directional surround renderer for fixed 5.1/7.1 files. |
| `dsp/dynamics.rs` | Dependency-free dynamic bass, adaptive loudness, and stereo-linked smart limiter shared by Vela and `VelaDynamics050.dll`. |
| `hardware.rs` | Typed DAC adapter with MIDI port checks and bounded parameters. Keep raw packets and arbitrary file paths out of IPC. |
| `monitor.rs` | Consumes a bounded queue from the render callback. A Hann window and a single complex FFT measure both channels before logarithmic grouping. The Windows mix monitor runs separately and times out if the webview stops polling. |
| `taskbar.rs` | Windows taskbar, single-instance activation, and notification area tray integration. |

## Standalone Plug-in (`src-tauri/plugin/lib.rs`)

Compiles `src-tauri/src/dsp/dynamics.rs` into a dependency-free x64 `cdylib` (`VelaDynamics050.dll`) used optionally by Equalizer APO for system-wide dynamics on the Audiocular Spark.

## Hardware Adapters (`hardware.rs`)

RME support follows the [manufacturer's MIDI protocol](https://www.rme-audio.de/downloads/adi2remote_midi_protocol.zip), version 1.2. The adapter addresses line output on ADI-2 DAC, ADI-2 Pro, and ADI-2/4 Pro, exposing `SD Sharp`, `SD Slow`, `Sharp`, and `Slow`. A successful send confirms transport only — check the active setting on the device (no MIDI readback is implemented).

To add a vendor adapter:
1. Identify its hardware or MIDI port reliably.
2. Define bounded, valid settings in Rust.
3. Implement byte encoding with unit tests.
4. Expose only supported controls through typed IPC commands.

## External Technical References

- Microsoft: [IsFormatSupported](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudioclient-isformatsupported)
- Microsoft: [Exclusive-Mode Streams](https://learn.microsoft.com/en-us/windows/win32/coreaudio/exclusive-mode-streams)
- Microsoft: [IAudioClient3::GetSharedModeEnginePeriod](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudioclient3-getsharedmodeengineperiod)
- Microsoft: [Low-Latency Audio](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/low-latency-audio)
- Equalizer APO: [Configuration Reference](https://sourceforge.net/p/equalizerapo/wiki/Configuration%20reference/)
- Steinberg / Rust crate: [maolan-asio](https://docs.rs/maolan-asio/0.0.1/maolan_asio/)
- RME Audio: [ADI-2 Remote MIDI Protocol v1.2](https://www.rme-audio.de/downloads/adi2remote_midi_protocol.zip)
