# Contributing to Vela

Thanks for taking the time to contribute to Vela! Every bug report, benchmark, hardware adapter, and pull request helps make the project better.

## Prerequisites

- **Windows 11 x64** (or Windows 10 x64 for building)
- **Node.js 22.12+** (CI uses Node 24)
- **Stable Rust** (`x86_64-pc-windows-msvc`) with `clippy` and `rustfmt`
- **Visual Studio C++ Build Tools** with the Windows SDK
- **Microsoft Edge WebView2** runtime

## Development Setup

```powershell
git clone https://github.com/shobhitkmr1/vela-dac.git
cd vela-dac
npm.cmd ci
npm.cmd run desktop
```

For quick frontend-only iteration (Web Audio preview at `http://127.0.0.1:1420`):

```powershell
npm.cmd run dev
```

## Coding Standards

- **Frontend (`src/`)**: TypeScript strict mode, formatted with Prettier (`npm.cmd run format`). Config lives in `.prettierrc`.
- **Rust (`src-tauri/`)**: Formatted with `rustfmt` and clean under `clippy --all-targets -- -D warnings`.
- **IPC boundaries**: Keep raw MIDI packets and arbitrary file paths out of Tauri IPC commands.
- **Real-time audio path**: Avoid file I/O, UI calls, allocations, and application mutexes inside render callbacks.
- **Dependencies**: If you add or update npm or Cargo dependencies, regenerate license notices with `node scripts/notices.mjs` and commit the updated `THIRD-PARTY.txt`.

## Checks Before Opening a Pull Request

Run the same checks enforced by `.github/workflows/windows.yml`:

```powershell
npm.cmd test
npm.cmd run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
npm.cmd run check:native
npm.cmd run test:native
npm.cmd run test:plugin
```

If you have compatible Windows audio hardware, you may also run the opt-in tests described in [docs/HARDWARE_TESTING.md](docs/HARDWARE_TESTING.md).

## Adding a DAC Hardware Adapter

Manufacturer-specific USB/MIDI controls live in `src-tauri/src/hardware.rs`. When proposing a new adapter:

1. Identify the hardware or MIDI port reliably using a documented protocol.
2. Define bounded, valid settings as typed Rust enums/structs.
3. Implement byte-level encoding with unit tests in Rust.
4. Expose only verified, supported controls through typed IPC commands.
5. Clearly document what was tested on physical hardware vs. unit-tested only.

## Pull Request Process

- Keep PRs focused and small where possible.
- Update relevant documentation in `docs/` when changing user-facing behavior.
- Note any hardware tested (DAC model, Windows version, WASAPI/ASIO mode, Equalizer APO version).

## License

By contributing, you agree that your contributions will be licensed under the [MIT License](LICENSE).
