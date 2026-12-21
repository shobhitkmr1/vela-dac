# Hardware Testing & Verification

The standard CI test suites (`npm test`, `npm run test:native`, `npm run test:plugin`) use generated data and require no physical audio hardware.

## Opt-in Host Audio Tests

The following opt-in tests require the Windows audio service. The exclusive test checks for active sessions first and needs an idle default USB DAC supporting 24-bit PCM at its current mix rate. The stream tests send digital silence and do not write endpoint volume.

```powershell
cargo test --release --manifest-path src-tauri/Cargo.toml enumerate_host -- --ignored --nocapture
cargo test --release --manifest-path src-tauri/Cargo.toml silent_ -- --ignored --nocapture --test-threads=1
```

## Development Machine Summary

The development machine detected an **Audiocular Spark** and a **Realtek** output:
- The Spark driver reported **18 exclusive PCM combinations**.
- Short silent playback checks passed at **384 kHz in shared mode** and at **384 kHz, 24-bit in exclusive mode**.
- No physical **ASIO** driver or **RME** control port was available for end-to-end testing.
- Buffer size and source underrun counters do not measure acoustic latency or signal quality.

## Spark Verification (0.2.0)

Windows reported Equalizer APO's post-mix class on the Spark and the Windows audio engine loaded the effect DLL. Equalizer APO 1.4.2's offline benchmark matched the Spark endpoint ID and skipped the Realtek endpoint.

A second check sent generated left-channel tones through two separate synthetic device IDs using a −3 dB preamp, ten −0.6 dB bell filters centered at 1 kHz, width 120%, balance 25% right, and a 5 kHz low-pass filter:

| Mix rate | Filter | Left channel gain at 1 kHz | Left channel gain at 12 kHz |
| --- | --- | --- | --- |
| 48 kHz | IIR | −10.68 dB | −23.51 dB |
| 48 kHz | FIR | −10.67 dB | Below 16-bit test resolution |
| 384 kHz | IIR | −10.67 dB | −20.08 dB |
| 384 kHz | FIR | −10.68 dB | Below 16-bit test resolution |

### Exporting Benchmark Fixtures

```powershell
cargo test --release --manifest-path src-tauri/Cargo.toml export_benchmark_profiles -- --ignored
```

This writes fixtures under `src-tauri/target/benchmark` without editing the system profile. The numbers above describe the digital benchmark, not a microphone measurement or a test of each media application.

The same export generates `spatial.txt` and native float references. With a flat EQ, neutral width and balance, Pulse enabled, and no other filters, the installed Equalizer APO 1.4.2 offline benchmark matched the Rust output to within **one 16-bit PCM step** for left, right, and centered impulses at 44.1, 48, and 384 kHz. The direct impulse arrived at sample zero.

## Studio Checks (0.5.0)

The Studio export adds `studio.txt` and matching float references. With imaging, Pulse, and the dynamics plug-in enabled, maximum differences in 16-bit PCM steps measured:
- **0.50** at 44.1 kHz
- **0.51** at 48 kHz
- **0.56** at 384 kHz

The benchmark used a separate synthetic device ID. Reproducing the Studio test requires `VelaDynamics050.dll`.

A muted WASAPI Shared smoke test ran on the Audiocular Spark at **384 kHz** with a reported **5,912-frame buffer** (15.4 ms — one component of playback latency) and **zero source underruns**. It rendered the last second of a test signal with player volume at zero.

A separate in-memory stress test of the shipped DLL held stereo-linked sample peaks to **−1.0 dBFS** at 44.1, 48, 96, 192, 384, and 768 kHz. The plug-in reported zero lookahead. Actual listening results, app-specific routing, and end-to-end latency were not measured.
