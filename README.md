<div align="center">
  <img src="app-icon.svg" alt="Vela logo" width="88" height="88" />
  <h1>Vela</h1>
  <p><strong>Windows 11 x64 USB DAC controller, stereo player, and DSP studio.</strong></p>
  <p>Built with Tauri 2, React 19, TypeScript, and Rust. Runs 100% locally with zero telemetry.</p>

  <p>
    <a href="https://github.com/shobhitkmr1/vela-dac/actions/workflows/windows.yml">
      <img src="https://github.com/shobhitkmr1/vela-dac/actions/workflows/windows.yml/badge.svg" alt="Windows CI" />
    </a>
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/license-MIT-5af6d4?style=flat-square" alt="MIT License" />
    </a>
    <img src="https://img.shields.io/badge/version-0.5.1-blue?style=flat-square" alt="Version 0.5.1" />
    <img src="https://img.shields.io/badge/platform-Windows%2011%20x64-0078D6?style=flat-square" alt="Windows 11 x64" />
    <img src="https://img.shields.io/badge/stack-Tauri%202%20%C2%B7%20Rust%20%C2%B7%20React%2019-1f2937?style=flat-square" alt="Tauri 2, Rust, React 19" />
  </p>

  <p>
    <a href="#features">Features</a> &middot;
    <a href="#quick-start">Quick Start</a> &middot;
    <a href="#architecture">Architecture</a> &middot;
    <a href="#build-and-verify">Build &amp; Verify</a> &middot;
    <a href="#documentation">Documentation</a> &middot;
    <a href="#license">License</a>
  </p>
</div>

<br />

<p align="center">
  <img src="public/dac.png" alt="Illustrative desktop DAC render shown in the Vela dashboard" width="680" />
  <br />
  <sub><em>Illustrative hardware render displayed inside the Vela dashboard.</em></sub>
</p>

## Overview

**Vela** is an MIT-licensed Windows 11 x64 desktop application for controlling USB DAC playback endpoints, auditioning local audio files with real-time DSP, and driving system-wide shared-mode DSP on the **Audiocular Spark** through Equalizer APO. It starts with playback stopped, caps restored player volume at 65% on launch, and keeps all audio processing strictly on your machine.

## Features

| Area | Highlights |
| --- | --- |
| **Playback Engine** | Stereo/mono `WAV`, `FLAC`, `MP3`, `Ogg Vorbis`, `AAC`, and `M4A` decoding via Symphonia with 96-tap polyphase sinc resampling, plus fixed-layout 5.1/7.1 headphone downmix and 100/440/1,000 Hz test tones |
| **Windows Audio Modes** | **WASAPI Shared** (`IAudioClient3` low-period negotiation), **WASAPI Exclusive** (16/24/32-bit PCM probing), and on-demand 64-bit **ASIO** output |
| **20-Band Parametric EQ & Filters** | Dual 10-band banks (1–10 and 11–20), draggable response chart, 24 built-in EQ profiles, stereo width, balance, preamp headroom, and optional IIR or 257-tap linear-phase FIR low-pass/high-pass filters |
| **Sound Studio** | Mid/side imaging (`Bass center`, `Vocal clarity`, `Instrument detail`), spherical-head `Binaural 3D`, `Dynamic bass`, `Adaptive loudness`, stereo-linked `Smart limiter` (−1 dBFS ceiling), AutoEq `.txt` headphone profile import, live FFT spectrum, correlation meter, and optional WASAPI loopback mix monitor |
| **Spatial Audio** | Five tuned headphone modes (`Pulse`, `Studio`, `Live`, `Cinema`, `Gaming`), parallel delay/reflection processing with zero direct-path delay, and a built-in stereo beat demo |
| **Audiocular Spark System DSP** | Optional [Equalizer APO](https://sourceforge.net/projects/equalizerapo/files/1.4.2/) integration with device-scoped presets, automatic reconnect recall, backup/recovery (`Vela-before-Spark.bak`), and optional `VelaDynamics050.dll` system dynamics VST plug-in |
| **Hardware Filter Control** | Typed MIDI adapter for **RME ADI-2 DAC / Pro / 2/4 Pro** line-output D/A filter selection (`SD Sharp`, `SD Slow`, `Sharp`, `Slow`) |
| **Taskbar & System Tray** | Single-instance window behavior, **Keep on taskbar** default, **Hide to tray**, view shortcuts from the tray menu, OLED black theme, four accent colors, and compact mode |
| **Privacy & Safety** | No network access, no accounts, no telemetry, no microphone recording, safe strict AutoEq parsing, and CSP-locked WebView2 UI |

## Quick Start

> **Note:** Local builds and GitHub Release binaries are currently unsigned. Review the source or build locally if your environment requires signed executables.

1. Run **`Vela.exe`** (portable) or **`Vela_<version>_x64-setup.exe`** (per-user NSIS installer). Both require the Microsoft Edge WebView2 runtime.
2. Click the device name on the dashboard to select your playback endpoint (active USB outputs are preferred on first launch).
3. Start in **WASAPI Shared** and check Windows volume under **Devices** before playing. The main dial adjusts Vela alone (capped at 65% on launch).
4. Use the folder button to open a local track, or pick a 100/440/1,000 Hz sine test tone from the source menu. Press `Space` to toggle playback.
5. Open **Equalizer**, **Spatial**, **Studio**, or **DSP & Filters** to shape the sound. See [docs/USER_GUIDE.md](docs/USER_GUIDE.md) for the complete walkthrough.

For system-wide EQ, spatial audio, and dynamics on the **Audiocular Spark** (including first-time Equalizer APO setup and recovery), see [docs/SPARK_SYSTEM_DSP.md](docs/SPARK_SYSTEM_DSP.md).

## Architecture

```mermaid
flowchart LR
    Src["Audio File / Test Tone<br/>(WAV, FLAC, MP3, Ogg, AAC, M4A)"] --> Dec["Symphonia Decoder<br/>+ 5.1/7.1 Downmix<br/>+ 96-tap Sinc Resampler"]
    Dec --> Eng["Lock-Free Render Engine<br/>(engine.rs)"]
    Eng --> Dsp["Local DSP Chain<br/>20-band EQ · Studio · Spatial<br/>Dynamics · IIR / 257-tap FIR"]
    Dsp --> Out["Audio Backend<br/>WASAPI Shared / Exclusive / ASIO"]
    Eng -.-> Mon["FFT Spectrum & Meters<br/>(monitor.rs)"]
    Out --> Dac["USB DAC / Endpoint"]
    Apo["Equalizer APO Writer<br/>(apo.rs + VelaDynamics050.dll)"] -.->|"Shared mode<br/>(Audiocular Spark)"| Dac
```

- **Frontend (`src/`)**: React 19 + TypeScript UI, interactive EQ chart, Sound Studio visualizer, Web Audio browser preview, and typed Tauri IPC client.
- **Native Backend (`src-tauri/src/`)**: Rust audio engine, COM endpoint enumeration, WASAPI/ASIO rendering, Equalizer APO preset & notification worker, MIDI hardware adapter, and taskbar/tray integration.
- **Dynamics Plug-in (`src-tauri/plugin/lib.rs`)**: Dependency-free x64 stereo VST DLL (`VelaDynamics050.dll`) sharing the exact DSP code in `src-tauri/src/dsp/dynamics.rs`.
- **Shared Model (`src/spatial.json`)**: Single source of truth for spatial acoustics across native Rust DSP, Equalizer APO output, and the browser preview.

Full module breakdown and design references live in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Build and Verify

### Prerequisites

- **Windows 11 x64** (or Windows 10 x64 for building)
- **Node.js 22.12+** (CI uses Node 24)
- **Stable Rust** (`x86_64-pc-windows-msvc`) with `clippy` and `rustfmt`
- **Visual Studio C++ Build Tools** with the Windows SDK
- **Microsoft Edge WebView2** runtime

### Development

```powershell
npm.cmd ci
npm.cmd run desktop
```

For a browser-only UI preview at `http://127.0.0.1:1420` (uses Web Audio instead of native WASAPI/ASIO/Studio):

```powershell
npm.cmd run dev
```

### Verification & Production Packaging

```powershell
npm.cmd test
npm.cmd run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
npm.cmd run check:native
npm.cmd run test:native
npm.cmd run test:plugin
npm.cmd run package
```

`npm.cmd run package` outputs:
- Portable executable: `src-tauri/target/release/vela-dac.exe`
- Per-user NSIS installer: `src-tauri/target/release/bundle/nsis/`
- Dynamics plug-in DLL: `src-tauri/target/VelaDynamics050.dll`

Regenerate dependency license notices after updating npm or Cargo dependencies:

```powershell
node scripts/notices.mjs
```

## Verification Snapshot

| Check | Result | Details |
| --- | --- | --- |
| **Spark 0.2.0 EQ / Filter Benchmark** | Verified | Equalizer APO 1.4.2 offline benchmark matched target 1 kHz / 12 kHz gains at 48 kHz and 384 kHz (IIR & FIR) |
| **Spark Spatial Parity** | ≤ 1 LSB | Matches native Rust float output within one 16-bit PCM step at 44.1, 48, and 384 kHz; zero direct-path delay |
| **Studio 0.5.0 + Dynamics DLL** | 0.50–0.56 LSB | Max difference in 16-bit steps vs. reference at 44.1, 48, and 384 kHz; limiter holds peaks to −1.0 dBFS up to 768 kHz |
| **WASAPI Shared / Exclusive (Spark)** | Passed | Silent smoke checks at 384 kHz shared and 384 kHz / 24-bit exclusive with zero source underruns |

No physical ASIO driver or RME MIDI port was available for end-to-end hardware verification. Full commands, tables, and caveats are in [docs/HARDWARE_TESTING.md](docs/HARDWARE_TESTING.md).

## Documentation

| Document | Contents |
| --- | --- |
| [docs/USER_GUIDE.md](docs/USER_GUIDE.md) | Listening guide, taskbar/tray options, Sound Studio, Spatial modes, Spark presets, and control scopes |
| [docs/SPARK_SYSTEM_DSP.md](docs/SPARK_SYSTEM_DSP.md) | Audiocular Spark system-wide DSP setup, Equalizer APO files/recovery, and `VelaDynamics050.dll` |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Detailed frontend, native Rust, DSP, hardware adapter, and metering architecture |
| [docs/HARDWARE_TESTING.md](docs/HARDWARE_TESTING.md) | Opt-in hardware tests, benchmark fixture export, and verification tables |
| [CHANGELOG.md](CHANGELOG.md) | Release history from `0.1.0` through `0.5.1` |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Development workflow, coding standards, PR checklist, and adding DAC adapters |
| [SECURITY.md](SECURITY.md) | Supported versions, vulnerability reporting, and security boundaries |
| [ROADMAP.md](ROADMAP.md) | Potential future improvements and open verification items |
| [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) | Community standards |

## License

MIT License — see [LICENSE](LICENSE) and [THIRD-PARTY.txt](THIRD-PARTY.txt).

ASIO is a trademark of Steinberg Media Technologies GmbH. Equalizer APO is a separate, optionally installed third-party project.
