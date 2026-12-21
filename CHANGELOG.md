# Changelog

All notable changes to Vela are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.5.1] - 2026-12-21

### Added
- **Windows taskbar and notification area integration** (`taskbar.rs`):
  - **Keep on taskbar** default close behavior (title-bar × or `Alt+F4` minimizes instead of quitting).
  - Single-instance activation restores the existing window without opening a duplicate audio session or reloading the saved preset.
  - System tray menu with shortcuts to Equalizer, Spatial audio, Sound studio, DSP & Filters, Devices, and Settings.
  - **Hide to tray** option and **Settings → When I close Vela** selector (`Keep on taskbar`, `Hide to tray`, `Quit Vela`).

### Changed
- Clarified quit semantics across UI and documentation (`Quit Vela` cleanly releases audio streams and restores any enabled reconnect preset).

## [0.5.0] - 2026-12-21

### Added
- **Sound Studio** (`src/Studio.tsx`, `src-tauri/src/dsp/studio.rs`):
  - Mid/side imaging controls: **Bass center**, **Vocal clarity**, and **Instrument detail** with static boost compensation.
  - Spherical-head **Binaural 3D** virtual speaker renderer (±38°).
  - **Dynamic bass**, **Adaptive loudness**, and stereo-linked **Smart limiter** (−1 dBFS ceiling, 85 ms recovery).
  - Fixed-layout **5.1 and 7.1 surround** headphone downmix during file decoding.
  - **AutoEq `ParametricEQ.txt`** headphone profile import with strict validation (`src/correction.ts`).
  - Live FFT spectrum analyzer, L/R correlation meter, render load/buffer/FIR delay readouts, and optional **Windows mix** WASAPI loopback monitor.
  - Theme settings: OLED black, four accent colors, and compact mode.
- **20-band Parametric EQ** (dual 10-band banks: `1–10` and `11–20`).
- **Standalone Dynamics plug-in (`VelaDynamics050.dll`)** compiled from shared dependency-free Rust DSP code (`src-tauri/src/dsp/dynamics.rs`, `src-tauri/plugin/lib.rs`) for optional system-wide dynamics on the Audiocular Spark.
- Studio parity checks and DLL limiter stress verification up to 768 kHz.

## [0.4.0] - 2026-12-21

### Added
- **Device-scoped Spark presets** (`src-tauri/src/apo/preset.rs`):
  - Save, restore, and update one named combined DSP preset per linked Windows endpoint (`Vela-Spark-Preset-{endpoint GUID}.json`).
  - **Use on reconnect** automatic recall across unplug/reconnect and app restart via Windows `IMMNotificationClient` endpoint notifications.
  - Connection counter guarding newly restored profiles from stale queued edits.

## [0.3.0] - 2026-12-21

### Added
- **Headphone Spatial Audio** (`src/Spatial.tsx`, `src/spatial.json`, `src-tauri/src/dsp/spatial.rs`):
  - Five spatial modes: **Pulse**, **Studio**, **Live**, **Cinema**, and **Gaming** with **Separation** and **Room depth** controls.
  - Zero-delay direct path with parallel filtered side detail, 0.375 ms shadow delay, and early reflections (5.125–13.125 ms).
  - Built-in 15-second stereo beat demo and `--spark-pulse` launch flag.
- **18 new built-in EQ profiles** (24 total).
- Spatial parity verification between Rust output and Equalizer APO 1.4.2 offline benchmark.

## [0.2.0] - 2026-12-21

### Added
- **System-wide DSP on the Audiocular Spark** (`src-tauri/src/apo.rs`):
  - Optional Equalizer APO integration scoped to the Spark endpoint GUID with USB VID/PID and post-mix registration checks.
  - Live sync for EQ, preamp, stereo width, balance, and IIR/FIR pass filters with staged atomic file replacement.
  - Automatic `config.txt` backup (`Vela-before-Spark.bak`) and `--enable-spark` setup flag.
- Spark verification benchmark across 48 kHz and 384 kHz (IIR and 257-tap FIR).

## [0.1.0] - 2026-12-21

### Added
- Initial Windows 11 x64 release built with Tauri 2, React 19, TypeScript, and Rust.
- **Audio playback**: WAV, FLAC, MP3, Ogg Vorbis, AAC, and M4A decoding via Symphonia, 96-tap polyphase sinc resampling, and 100/440/1,000 Hz sine test tones.
- **Backends**: WASAPI Shared (`IAudioClient3`), WASAPI Exclusive (16/24/32-bit PCM probing), and on-demand 64-bit ASIO (`maolan-asio`).
- **DSP**: 10-band parametric EQ with draggable chart, preamp, stereo width, balance, and optional IIR / 257-tap linear-phase FIR low-pass/high-pass filters.
- **Hardware control**: Typed MIDI adapter for RME ADI-2 DAC / Pro / 2/4 Pro line-output D/A filters.
- Safe startup defaults (playback stopped, restored player volume capped at 65%).
