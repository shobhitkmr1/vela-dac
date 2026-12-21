# Roadmap

This document tracks potential future directions and open verification areas for Vela. Items listed here are goals rather than committed release dates.

## Release & Distribution
- Automated GitHub Releases with SHA-256 checksums via `.github/workflows/release.yml`
- Code signing for Windows portable executables, NSIS installers, and `VelaDynamics050.dll`

## Hardware Verification & Compatibility
- End-to-end verification against physical **ASIO** drivers
- End-to-end verification against physical **RME ADI-2** MIDI control ports (and optional readback if supported)
- Additional typed DAC/amp vendor control adapters using documented protocols

## DSP & Audio Engine
- Longer linear-phase FIR tap options for steeper low-frequency transitions at high sample rates
- Expanded Equalizer APO system-wide integration testing across additional USB DAC endpoints
