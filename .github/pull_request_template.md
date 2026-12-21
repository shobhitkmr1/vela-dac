## Summary

<!-- Briefly describe what this PR changes and why. -->

## Related Issues

<!-- e.g. Closes #12 -->

## Verification Checklist

- [ ] `npm.cmd test`
- [ ] `npm.cmd run build`
- [ ] `cargo fmt --manifest-path src-tauri/Cargo.toml --check`
- [ ] `npm.cmd run check:native`
- [ ] `npm.cmd run test:native`
- [ ] `npm.cmd run test:plugin`
- [ ] Regenerated `THIRD-PARTY.txt` with `node scripts/notices.mjs` (if dependencies changed)
- [ ] Updated documentation in `docs/` (if user-facing behavior changed)

## Hardware / Environment Tested

<!-- e.g. Windows 11 x64, Audiocular Spark, WASAPI Shared 384 kHz, or "Unit tests only" -->
