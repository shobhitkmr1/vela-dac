# Security Policy

## Supported Versions

Security fixes are applied to the latest minor release series:

| Version | Supported |
| --- | --- |
| `0.5.x` | Yes |
| `< 0.5.0` | No |

## Reporting a Vulnerability

Please **do not** open a public issue for security vulnerabilities.

Instead, report vulnerabilities privately using **GitHub Security Advisories** (**Security → Report a vulnerability** on this repository). Include:

- A description of the issue and its potential impact.
- Affected Vela version and Windows build.
- Minimal reproduction steps or proof of concept.

## Security Model & Known Trade-offs

- **Local-only operation**: Vela does not connect to the internet, run a background network listener, collect telemetry, store audio on disk, or read from a microphone.
- **Unsigned local builds**: Current portable executables and NSIS installers are unsigned. Always verify downloads against `SHA256SUMS.txt` or build directly from source.
- **WebView2 CSP**: `src-tauri/tauri.conf.json` enforces a strict Content Security Policy restricting network connections to Tauri IPC (`ipc: http://ipc.localhost`).
- **AutoEq import validation**: `src/correction.ts` accepts only 1–20 enabled `PK`/`LSC`/`HSC` filters and a single preamp within bounded ranges; arbitrary config commands, includes, and code are rejected.
- **Preset path safety**: Entered Spark preset names are never used as filesystem paths; presets are stored strictly as `Vela-Spark-Preset-{endpoint GUID}.json`.
- **Equalizer APO trade-off**: Equalizer APO is an optional third-party dependency distributed separately. Its installer sets the machine-wide Windows registry value `DisableProtectedAudioDG` to `1`, disabling protected audio process mode. Vela's link and bypass switches do not modify that setting or uninstall Equalizer APO. Review that change before installing Equalizer APO.
